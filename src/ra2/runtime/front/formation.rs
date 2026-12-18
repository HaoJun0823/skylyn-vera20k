//! Ground objective allocation (L1). No command, no lease and no native I/O.
//! Cohort membership and coordinate observation intent are scheduling facts;
//! every actual actor step still passes L2, Gateway and live writer preflight.
use super::{Contact,Front,Point,Unit,rotation::Post};
use crate::core::{ActorId,Tick};
use crate::ra2::runtime::campaign::{self,Directive,Mode};
use crate::ra2::{CellKey,l0::{
    advance_policy::{central_actor,ARMOUR_ASSEMBLE_FRAMES,FRONT_STALL_FRAMES},
    ordinary_policy::{ASSEMBLY_RADIUS,FRONT_SEPARATION},
    recon_policy::{self,COVERAGE_AGE,FAILED_CELL_COOLDOWN,REVISIT_AGE,PROGRESS_FRAMES},
    strategy_policy::{ARMY_TO_ATTACK,BASE_RAID_CELLS},
}};
use std::collections::{BTreeMap,BTreeSet};

const RESERVE:usize=2;
const MIN_ASSEMBLED:usize=6;
const MAX_FRONTS:usize=2;
const MAX_DEFENDERS:usize=3;
const MAX_RAIDS:usize=4;
const MAX_SCOUTS:usize=2;
const MAX_MEMORY:usize=128;
const FRONT_RETRY:Tick=900;

pub(super) fn dist(a:Point,b:Point)->i32{i32::from(a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)))}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub(super) struct Target { pub handle:i64,pub ty:i64 }
impl Target {
    pub fn of(c:Contact)->Self{Self{handle:c.target,ty:c.ty}}
    fn find(self,f:&Front)->Option<Contact>{f.contacts.iter().copied().find(|c|Self::of(*c)==self&&c.hp>0)}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum Duty { Defense, Muster(Point), Advance }
#[derive(Clone,Copy)]
pub(super) struct Assignment { pub target:Target,pub duty:Duty }
#[derive(Clone,Copy,PartialEq,Eq)]
enum Phase { Muster, Advance }

struct Wave {
    target:Target,
    members:BTreeMap<ActorId,i64>,
    anchor:Point,
    phase:Phase,
    until:Tick,
    progress_at:Tick,
    best:BTreeMap<ActorId,i32>,
    target_hp:i64,
    minimum:usize,
    cleanup:bool,
    owner:Option<i64>,
}
impl Wave {
    fn new(target:Contact,members:&[&Unit],now:Tick,minimum:usize,cleanup:bool,staging:bool,owner:Option<i64>)->Self{
        let cells=members.iter().map(|u|u.xy).collect::<Vec<_>>();
        let anchor=central_actor(&cells,target.xy);
        Self{target:Target::of(target),members:members.iter().map(|u|(u.id,u.ty)).collect(),
            anchor,phase:Phase::Muster,until:now.saturating_add(if staging{3600}else{ARMOUR_ASSEMBLE_FRAMES}),
            progress_at:now,best:BTreeMap::new(),target_hp:target.hp,minimum,cleanup,owner}
    }
    fn live<'a>(&self,front:&'a Front,eligible:&BTreeSet<ActorId>)->Vec<&'a Unit>{
        front.units.iter().filter(|u|self.members.get(&u.id)==Some(&u.ty)
            &&eligible.contains(&u.id)).collect()
    }
    /// A lower target HP or closer original member is progress, NOT damage
    /// attribution. Do not replace lost members or reset progress on pivots.
    fn review(&mut self,front:&Front,eligible:&BTreeSet<ActorId>,now:Tick,advance:bool)->bool{
        let Some(target)=self.target.find(front)else{return false;};
        let live=self.live(front,eligible);
        if live.len()<self.minimum||now>=self.until{return false;}
        let goal=if self.phase==Phase::Muster{self.anchor}else{target.xy};
        for u in &live{
            let d=dist(u.xy,goal);
            if self.best.get(&u.id).is_some_and(|old|d<*old){self.progress_at=now;}
            self.best.entry(u.id).and_modify(|old|*old=(*old).min(d)).or_insert(d);
        }
        if target.hp<self.target_hp{
            self.progress_at=now;self.target_hp=target.hp;
        }
        if self.phase==Phase::Muster
            &&live.iter().filter(|u|dist(u.xy,self.anchor)<=ASSEMBLY_RADIUS).count()>=self.minimum{
            // Waiting in a positively assembled staging position is not
            // outward advance, and is not invented progress.
            if !advance{return true;}
            self.phase=Phase::Advance;
            self.best.clear();
            self.progress_at=now;
            self.until=now.saturating_add(1800);
        }
        now.saturating_sub(self.progress_at)<FRONT_STALL_FRAMES
    }
}
#[derive(Clone,Copy)]
struct Site { post:Post,last_seen:Tick }
#[derive(Clone,Copy)]
struct Recon {
    post:Post,
    best:i32,
    progress_at:Tick,
    until:Tick,
}
#[derive(Default)]
pub(super) struct Board {
    waves:Vec<Wave>,
    blocked:BTreeMap<Target,Tick>,
    region_blocked:BTreeMap<(u16,u16),Tick>,
    pub assignments:BTreeMap<ActorId,Assignment>,
    pub reserve:BTreeSet<ActorId>,
    recon:BTreeMap<ActorId,Recon>,
    memory:BTreeMap<Target,Site>,
    coverage:BTreeMap<CellKey,Tick>,
    recon_blocked:BTreeMap<CellKey,Tick>,
    shared_sight:Vec<Post>,
    peer_claims:Vec<Post>,
    pub raided:bool,
}
impl Board {
    pub(super) fn shared_recon(&mut self,sight:Vec<Post>,peers:Vec<Post>){self.shared_sight=sight;self.peer_claims=peers;}
    pub fn objective_hints(&self)->Vec<(ActorId,i64)>{
        self.assignments.iter().map(|(&id,a)|(id,a.target.handle)).collect()
    }
    pub fn scout_hints(&self)->Vec<Post>{self.recon.values().map(|r|r.post).collect()}
    pub fn scout_actors(&self)->impl Iterator<Item=ActorId>+'_ {self.recon.keys().copied()}
    pub fn scout_goal(&self,id:ActorId)->Option<Post>{self.recon.get(&id).map(|r|r.post)}
    pub fn local(front:&Front,c:Contact)->bool{
        front.bases.iter().any(|&home|dist(home,c.xy)<=BASE_RAID_CELLS)
    }
    pub fn update(&mut self,front:&Front,now:Tick,protect:bool,free:&[&Unit],
        movable:&[&Unit],eligible:&BTreeSet<ActorId>,engaged:&BTreeMap<Target,usize>,focus:Option<(i64,i64)>,directive:Option<&Directive>){
        self.assignments.clear();
        self.reserve.clear();
        self.blocked.retain(|_,until|now<*until);
        self.region_blocked.retain(|_,until|now<*until);
        self.coverage.retain(|_,until|now<*until);
        self.recon_blocked.retain(|_,until|now<*until);
        let mut raids:Vec<_>=front.contacts.iter().copied()
            .filter(|&c|c.ty!=0&&c.hp>0&&Self::local(front,c)).collect();
        raids.sort_by_key(|c|(focus!=Some((c.target,c.ty)),front.bases.iter().map(|&p|dist(p,c.xy)).min(),c.building,c.target));
        // Distinct local contacts, not one closest threat for every unit.
        // Defend the first several raids round-robin, up to three each.
        raids.truncate(MAX_RAIDS);
        self.raided=!raids.is_empty();
        if self.raided||protect {
            self.waves.clear();
            let mut used=BTreeSet::new();
            let mut load=engaged.clone();
            for _ in 0..MAX_DEFENDERS{
                for &c in &raids{
                    let key=Target::of(c);
                    if load.get(&key).copied().unwrap_or(0)>=MAX_DEFENDERS{continue;}
                    if let Some(u)=movable.iter().copied().filter(|u|!used.contains(&u.id)
                        &&dist(u.xy,c.xy)<=BASE_RAID_CELLS*2)
                        .min_by_key(|u|{
                            // Prefer positive current matching pair when
                            // available; an unreviewed actor is just a hint.
                            let capable=u.tactical.as_ref().is_some_and(|s|s.current(now,u.cell)
                                &&s.pairs.iter().any(|p|p.victim.contact==c&&p.answer.is_some()));
                            (!capable,dist(u.xy,c.xy),std::cmp::Reverse(u.hp),u.id)
                        }){
                        used.insert(u.id);
                        *load.entry(key).or_default()+=1;
                        self.assignments.insert(u.id,Assignment{target:key,duty:Duty::Defense});
                    }
                }
            }
        }else{
            // Positive current complete front required to expand an
            // offensive cohort. Partial observations do not launch waves.
            let mut remaining=vec![];
            let mode=directive.map_or(Mode::Commit,|d|d.mode);
            let allow=directive.is_none_or(|d|d.launch());
            let advance=directive.is_none_or(|d|d.advance());
            for mut wave in std::mem::take(&mut self.waves){
                // Drop obsolete strategic cohort identities, never cancel a
                // native order by merely clearing this L1 scheduling hint.
                let target=wave.target.find(front);
                if let Some(d)=directive{
                    if matches!(d.phase,crate::ra2::l0::campaign_policy::Phase::Refit)
                        ||wave.cleanup!=(mode==Mode::Cleanup)&&allow{continue;}
                    if !allow{
                        if now<wave.until{remaining.push(wave);}
                        continue;
                    }
                    if target.is_some_and(|c|d.rank(c).is_none()||wave.owner!=d.owner(c)){continue;}
                }
                if front.complete&&wave.review(front,eligible,now,advance){remaining.push(wave);}
                else if !front.complete&&now<wave.until{remaining.push(wave);}
                else {
                    // Lost sight or expired/stalled cohort is not a victory.
                    self.blocked.insert(wave.target,now.saturating_add(FRONT_RETRY));
                    // A visible, actually stalled/expired advance may justify
                    // a brief regional pivot. Loss of sight alone cannot.
                    if directive.is_some()&&!wave.cleanup&&wave.phase==Phase::Advance
                        &&(now>=wave.until||now.saturating_sub(wave.progress_at)>=FRONT_STALL_FRAMES)
                        &&let Some(c)=target{
                        self.region_blocked.insert(campaign::region(c.xy),now.saturating_add(450));
                    }
                }
            }
            self.waves=remaining;
            let mut claimed:BTreeSet<_>=self.waves.iter().flat_map(|w|w.members.keys().copied()).collect();
            // For the actual campaign leave two independent idle reserves
            // at each separated home. Historical fixtures keep M05's two
            // closest reserve contract when no strategic frame is supplied.
            let mut sorted=free.to_vec();
            let homes=if directive.is_some(){campaign::homes(&front.bases)}else{vec![]};
            let mut reserves_ok=true;
            if directive.is_some(){
                for home in homes {
                    sorted.sort_by_key(|u|(dist(home,u.xy),u.id));
                    let local=sorted.iter().filter(|u|!claimed.contains(&u.id)&&!self.reserve.contains(&u.id)
                        &&dist(home,u.xy)<=BASE_RAID_CELLS).take(RESERVE).map(|u|u.id).collect::<Vec<_>>();
                    reserves_ok&=local.len()>=RESERVE;
                    self.reserve.extend(local);
                }
            }else{
                sorted.sort_by_key(|u|(front.bases.iter().map(|&p|dist(p,u.xy)).min().unwrap_or(i32::MAX),u.id));
                for u in sorted.iter().filter(|u|!claimed.contains(&u.id)
                    &&front.bases.iter().any(|&home|dist(u.xy,home)<=BASE_RAID_CELLS)).take(RESERVE){
                    self.reserve.insert(u.id);
                }
            }
            if front.complete&&allow&&reserves_ok&&!front.bases.is_empty(){
                let max_fronts=if mode==Mode::Cleanup||mode==Mode::Stage{1}else{MAX_FRONTS};
                let minimum=directive.map_or(ARMY_TO_ATTACK,|d|d.minimum);
                let size=directive.map_or(ARMY_TO_ATTACK,|d|d.size);
                while self.waves.len()<max_fronts&&self.reserve.len()>=RESERVE{
                    let mut pool:Vec<_>=free.iter().copied().filter(|u|!claimed.contains(&u.id)
                        &&!self.reserve.contains(&u.id)&&!self.recon.contains_key(&u.id)).collect();
                    if pool.len()<minimum{break;}
                    let cells=pool.iter().map(|u|u.xy).collect::<Vec<_>>();
                    let center=central_actor(&cells,cells[0]);
                    let target=front.contacts.iter().copied().filter(|c|c.hp>0&&c.ty!=0
                        &&directive.map_or(c.building,|d|d.rank(*c).is_some()
                            &&(mode==Mode::Cleanup||!self.region_blocked.contains_key(&campaign::region(c.xy))))
                        &&!self.blocked.contains_key(&Target::of(*c))
                        &&self.waves.iter().all(|w|w.target!=Target::of(*c)
                            &&w.target.find(front).is_some_and(|other|dist(c.xy,other.xy)>=FRONT_SEPARATION)))
                        .min_by_key(|c|(directive.and_then(|d|d.rank(*c)).unwrap_or(0),focus!=Some((c.target,c.ty)),dist(center,c.xy),c.target));
                    let Some(target)=target else{break;};
                    pool.sort_by_key(|u|(dist(u.xy,target.xy),dist(u.xy,center),u.id));
                    pool.truncate(size);
                    claimed.extend(pool.iter().map(|u|u.id));
                    let mut wave=Wave::new(target,&pool,now,directive.map_or(MIN_ASSEMBLED,|d|d.minimum),mode==Mode::Cleanup,mode==Mode::Stage,directive.and_then(|d|d.owner(target)));
                    // An already assembled group may launch in this very
                    // frame; otherwise only staging moves are proposed.
                    wave.review(front,eligible,now,advance);
                    self.waves.push(wave);
                }
                for wave in self.waves.iter().take(max_fronts){
                    let live=wave.live(front,eligible);
                    let cells=live.iter().map(|u|u.xy).collect::<Vec<_>>();
                    let center=central_actor(&cells,wave.anchor);
                    for u in live{
                        let duty=if !advance||wave.phase==Phase::Muster{Duty::Muster(wave.anchor)}
                            else if dist(u.xy,center)>FRONT_SEPARATION{Duty::Muster(center)}
                            else{Duty::Advance};
                        self.assignments.insert(u.id,Assignment{target:wave.target,duty});
                    }
                }
            }
        }
        self.update_recon(front,now,protect,free,eligible);
    }
    fn update_recon(&mut self,front:&Front,now:Tick,protect:bool,free:&[&Unit],eligible:&BTreeSet<ActorId>){
        for c in front.contacts.iter().filter(|c|c.building&&c.ty!=0&&c.hp>0){
            let key=Target::of(*c);
            if self.memory.len()<MAX_MEMORY||self.memory.contains_key(&key){
                self.memory.insert(key,Site{post:Post{cell:c.cell,xy:c.xy},last_seen:now});
            }
        }
        self.memory.retain(|_,v|now.saturating_sub(v.last_seen)<recon_policy::MOBILE_REPORT_AGE);
        for &cell in &front.scout_seen{
            self.coverage.insert(cell,now.saturating_add(COVERAGE_AGE));
        }
        let prior=std::mem::take(&mut self.recon);
        for (id,mut r) in prior{
            if self.coverage.contains_key(&r.post.cell)||self.shared_sight.iter().any(|p|p.cell==r.post.cell){continue;}
            if self.raided||protect||self.assignments.contains_key(&id)||!eligible.contains(&id){continue;}
            let Some(u)=front.units.iter().find(|u|u.id==id)else{continue;};
            let d=dist(u.xy,r.post.xy);
            if d<r.best{r.best=d;r.progress_at=now;}
            if now>=r.until||now.saturating_sub(r.progress_at)>=PROGRESS_FRAMES{
                self.recon_blocked.insert(r.post.cell,now.saturating_add(FAILED_CELL_COOLDOWN));
                continue;
            }
            self.recon.insert(id,r);
        }
        if !front.complete||self.raided||protect||front.bases.is_empty(){return;}
        let mut spare:Vec<_>=free.iter().copied().filter(|u|!self.reserve.contains(&u.id)
            &&!self.assignments.contains_key(&u.id)&&!self.recon.contains_key(&u.id)
            &&!self.waves.iter().any(|w|w.members.contains_key(&u.id))).collect();
        if spare.len()+self.recon.len()<4{return;}
        let slots=recon_policy::spare_search_slots(spare.len(),self.recon.len(),!front.contacts.is_empty())
            .min(MAX_SCOUTS.saturating_sub(self.recon.len()));
        let mut occupied:BTreeSet<_>=self.recon.values().map(|r|r.post.xy).collect();
        let mut goals:Vec<(u8,Post)>=front.points.iter().map(|&(cell,xy)|(1,Post{cell,xy})).collect();
        goals.extend(self.memory.iter().filter(|(key,s)|now.saturating_sub(s.last_seen)>=REVISIT_AGE
            &&key.find(front).is_none()).map(|(_,s)|(0,s.post)));
        for _ in 0..slots{
            let mut best=None;
            for &u in &spare{
                for &(kind,post) in &goals{
                    if self.coverage.contains_key(&post.cell)||self.recon_blocked.contains_key(&post.cell)
                        ||crate::ra2::runtime::long_game::near(&self.shared_sight,post)
                        ||crate::ra2::runtime::long_game::near(&self.peer_claims,post)
                        ||!recon_policy::separated(post.xy,&occupied)
                        ||front.bases.iter().any(|&home|dist(home,post.xy)<=24){continue;}
                    let k=(kind,dist(u.xy,post.xy),u.id,post.cell);
                    if best.as_ref().is_none_or(|(old,_,_)|k<*old){best=Some((k,u,post));}
                }
            }
            let Some((_,u,post))=best else{break;};
            self.recon.insert(u.id,Recon{post,best:dist(u.xy,post.xy),progress_at:now,
                until:now.saturating_add(1800)});
            occupied.insert(post.xy);
            spare.retain(|x|x.id!=u.id);
        }
    }
}

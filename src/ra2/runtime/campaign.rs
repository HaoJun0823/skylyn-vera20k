//! M15: visibility-limited strategic memory and land campaign discipline.
//! A region or remembered contact is never a target authorization. The
//! existing formation and engagement board consumes only fresh Front contacts.
use super::{HostSnapshot, Role, Runtime, front::{Contact as LandContact, rotation::Post}, mobility::{Contact, TargetDomain}};
use crate::{core::{ActorId,Domain,Tick},ra2::{CellKey,l0::{campaign_policy::{Campaign,Phase,Picture},plan_policy::BuildPlanItem as Item}}};
use std::collections::{BTreeMap,BTreeSet};

const MEMORY_LIMIT:usize=192;
const MAX_MARKS:usize=256;
const STATIC_AGE:Tick=5400;
const MOBILE_AGE:Tick=900;
const AIR_AGE:Tick=450;
const FORCE_AGE:Tick=300;
const CLEANUP_DWELL:Tick=180;
const REGION:u16=24;
const RECHECK_AGE:Tick=1200;
const MAX_RECHECK:usize=64;
#[derive(Clone,Copy)]
struct Recheck{post:Post,source_seen:Tick,checked:Tick}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Kind { Production, StaticThreat, Miner, Passive, Combat, Unknown }
impl Kind {
    fn soft(self)->bool{matches!(self,Self::Miner|Self::Passive)}
    fn priority(self)->u8{match self{Self::Production=>0,Self::Passive=>1,Self::Miner=>2,Self::StaticThreat=>3,Self::Combat=>4,Self::Unknown=>5}}
    fn weight(self)->u32{match self{Self::StaticThreat|Self::Unknown=>4,Self::Combat=>2,Self::Production=>1,_=>0}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Sight{
    pub contact:Contact,
    // Player-projected owner (including disguise semantics), not hidden owner.
    pub owner:i64,
    pub kind:Kind,
}
impl Sight{
    fn age(self)->Tick{if self.contact.building{STATIC_AGE}else if self.contact.domain==TargetDomain::Air{AIR_AGE}else{MOBILE_AGE}}
    fn key(self)->(i64,i64){(self.contact.id,self.contact.ty)}
    fn matches(self,c:LandContact)->bool{
        self.contact.domain==TargetDomain::Land&&self.contact.id==c.target&&self.contact.ty==c.ty
            &&self.contact.at.cell==c.cell&&self.contact.at.xy==c.xy&&self.contact.hp==c.hp&&self.contact.building==c.building
    }
}
#[derive(Clone,Debug,Default)]
pub struct Frame{
    pub at:Tick,
    /// Complete current visible list, not complete enemy census.
    pub complete:bool,
    pub sightings:Vec<Sight>,
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Region{
    /// Positive contacts in the latest review; never a declaration of control.
    pub visible:u32,
    pub hostile_assets:u32,
    pub memory_pressure:u32,
    pub own_core:u32,
    pub last_checked:Option<Tick>,
}
impl Region{
    pub fn caution(self)->u32{self.memory_pressure}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Mode{Hold,Stage,Commit,Cleanup}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Directive{
    pub at:Tick,pub phase:Phase,pub mode:Mode,
    /// Ordered, current typed targets only. Cleanup may include a mobile miner.
    pub targets:Vec<(i64,i64)>,
    pub owners:BTreeMap<(i64,i64),i64>,
    pub size:usize,pub minimum:usize,
}
impl Directive {
    fn hold(at:Tick,phase:Phase)->Self{Self{at,phase,mode:Mode::Hold,targets:vec![],owners:BTreeMap::new(),size:0,minimum:0}}
    pub fn owner(&self,c:LandContact)->Option<i64>{self.owners.get(&(c.target,c.ty)).copied()}
    pub fn rank(&self,c:LandContact)->Option<usize>{self.targets.iter().position(|&key|key==(c.target,c.ty))}
    pub fn launch(&self)->bool{matches!(self.mode,Mode::Stage|Mode::Commit|Mode::Cleanup)}
    pub fn advance(&self)->bool{matches!(self.mode,Mode::Commit|Mode::Cleanup)}
}
#[derive(Clone,Copy)]
struct Memory { sight:Sight, seen:Tick }
impl Memory{
    fn pressure(self,now:Tick)->u32{
        let age=now.saturating_sub(self.seen);
        let life=self.sight.age();
        // Linear integer decay, positive until expiry for a known threat.
        ((u64::from(self.sight.kind.weight())*(life.saturating_sub(age))).div_ceil(life)) as u32
    }
}
fn distance(a:(u16,u16),b:(u16,u16))->u16{a.0.abs_diff(b.0).max(a.1.abs_diff(b.1))}
pub(super) fn region(at:(u16,u16))->(u16,u16){(at.0/REGION,at.1/REGION)}
/// Merge only nearby core anchors (do not count every building as a separate base).
pub(super) fn homes(points:&[(u16,u16)])->Vec<(u16,u16)>{
    let mut points=points.to_vec();points.sort_unstable();points.dedup();
    let mut homes=vec![];
    for p in points{if homes.iter().all(|&h|distance(h,p)>18){homes.push(p);}}
    homes
}
#[derive(Default)]
pub(super) struct State{
    enabled:bool,
    memory:BTreeMap<i64,Memory>,
    marks:BTreeMap<CellKey,(Tick,(u16,u16))>,
    production_seen:BTreeMap<i64,Tick>,
    rechecks:BTreeMap<CellKey,Recheck>,
    regions:BTreeMap<(u16,u16),Region>,
    campaign:Campaign,
    force_at:Option<Tick>,
    cohort:Vec<(ActorId,i64)>,
    cleanup:Option<((i64,i64,i64),Tick,Tick)>,
    directive:Option<Directive>,
    last:Option<Tick>,
}
impl State{
    fn expire(&mut self,f:&HostSnapshot){
        self.memory.retain(|raw,m|f.now>=m.seen&&f.now-m.seen<m.sight.age()&&!f.own_handles.contains(raw));
        self.production_seen.retain(|_,t|f.now>=*t&&f.now-*t<STATIC_AGE);
        self.rechecks.retain(|_,s|f.now>=s.source_seen&&f.now-s.source_seen<STATIC_AGE);
        self.marks.retain(|_,(t,_)|f.now>=*t&&f.now-*t<STATIC_AGE);
    }
    fn pressure_near(&self,at:(u16,u16),now:Tick)->u32{
        self.memory.values().filter(|m|distance(m.sight.contact.at.xy,at)<=REGION)
            .fold(0u32,|n,m|n.saturating_add(m.pressure(now)))
    }
    fn observe_memory(&mut self,f:&HostSnapshot,frame:&Frame,complete:bool){
        let present=frame.sightings.iter().map(|s|s.contact.id).collect::<BTreeSet<_>>();
        // M19 joins exact current shared sight with the complete visible
        // contact list. Missing contact is only a local origin recheck.
        let shared=f.aux_production.long_game.as_ref().filter(|g|g.at==f.now)
            .map_or(&[][..],|g|g.sight.as_slice());
        let mut checked:BTreeSet<_>=shared.iter().take(48).map(|p|p.cell).collect();
        if let Some(front)=&f.front{checked.extend(front.scout_seen.iter().copied());}
        for &p in shared.iter().take(48).filter(|p|p.cell.0!=0){
            self.marks.insert(p.cell,(f.now,p.xy));
        }
        if complete{
            for m in self.memory.values().filter(|m|m.sight.contact.building
                &&matches!(m.sight.kind,Kind::Production|Kind::StaticThreat)
                &&!present.contains(&m.sight.contact.id)&&checked.contains(&m.sight.contact.at.cell)){
                let post=m.sight.contact.at;
                self.rechecks.insert(post.cell,Recheck{post,source_seen:m.seen,checked:f.now});
            }
            for s in self.rechecks.values_mut().filter(|s|checked.contains(&s.post.cell)){s.checked=f.now;}
        }

        if let Some(front)=&f.front{
            // Only a positive sight-gated Obstructed read counts as checking
            // a cell. A missing target in fog or a partial scan proves nothing.
            for &cell in &front.scout_seen{
                let xy=front.points.iter().find(|(c,_)|*c==cell).map(|(_,xy)|*xy)
                    .or_else(||self.memory.values().find(|m|m.sight.contact.at.cell==cell).map(|m|m.sight.contact.at.xy));
                if let Some(xy)=xy{self.marks.insert(cell,(f.now,xy));}
            }
            if complete{
                self.memory.retain(|raw,m|!m.sight.contact.building||present.contains(raw)||!front.scout_seen.contains(&m.sight.contact.at.cell));
                // A rechecked origin no longer has this visible contact; no kill credit.
            }
        }
        if complete{
            self.memory.retain(|raw,m|!m.sight.contact.building||present.contains(raw)
                ||!shared.iter().take(48).any(|p|*p==m.sight.contact.at));
        }
        while self.rechecks.len()>MAX_RECHECK{
            let Some(cell)=self.rechecks.iter().min_by_key(|(c,s)|(s.source_seen,**c)).map(|(c,_)|*c)else{break;};
            self.rechecks.remove(&cell);
        }
        for &s in &frame.sightings{
            if s.contact.building{self.rechecks.remove(&s.contact.at.cell);}
            if s.kind==Kind::Production{self.production_seen.insert(s.owner,f.now);}
            self.memory.insert(s.contact.id,Memory{sight:s,seen:f.now});
        }
        while self.memory.len()>MEMORY_LIMIT{
            let Some(raw)=self.memory.iter().min_by_key(|(raw,m)|(m.seen,m.sight.contact.building,**raw)).map(|(raw,_)|*raw)else{break;};
            self.memory.remove(&raw);
        }
        while self.marks.len()>MAX_MARKS{
            let Some(cell)=self.marks.iter().min_by_key(|(c,(t,_))|(*t,**c)).map(|(c,_)|*c)else{break;};
            self.marks.remove(&cell);
        }
        // House memory is bounded independently of object memory.
        while self.production_seen.len()>32{
            let Some(owner)=self.production_seen.iter().min_by_key(|(id,t)|(**t,**id)).map(|(id,_)|*id)else{break;};
            self.production_seen.remove(&owner);
        }
    }
    fn rebuild_regions(&mut self,f:&HostSnapshot,frame:Option<&Frame>){
        self.regions.clear();
        for m in self.memory.values(){
            let r=self.regions.entry(region(m.sight.contact.at.xy)).or_default();
            r.memory_pressure=r.memory_pressure.saturating_add(m.pressure(f.now));
            if m.sight.contact.building{r.hostile_assets=r.hostile_assets.saturating_add(1);}
        }
        if let Some(frame)=frame{for s in &frame.sightings{
            self.regions.entry(region(s.contact.at.xy)).or_default().visible+=1;
        }}
        for &(at,xy) in self.marks.values(){
            let r=self.regions.entry(region(xy)).or_default();
            r.last_checked=Some(r.last_checked.map_or(at,|old|old.max(at)));
        }
        if let Some(t)=&f.aux_production.theater{
            for c in t.cores.iter().filter(|c|c.live(f)){self.regions.entry(region(c.at.xy)).or_default().own_core+=1;}
        }
    }
    pub(super) fn observe(&mut self,f:&HostSnapshot,protect:bool,refitting:bool){
        if !f.autonomous{return;}
        if f.aux_production.campaign.is_none()&&!self.enabled{return;} // compatibility for older offline fixtures
        self.enabled=true;
        if self.last.is_some_and(|t|f.now<=t){return;}
        self.last=Some(f.now);
        self.expire(f);
        self.directive=Some(Directive::hold(f.now,self.campaign.phase()));
        let economy=f.assets.iter().any(|a|a.ready&&a.role==Role::Yard)
            &&f.assets.iter().any(|a|a.ready&&a.role==Role::Building(Item::Refinery))
            &&f.assets.iter().any(|a|a.role==Role::Truck);
        let Some(frame)=f.aux_production.campaign.as_ref().filter(|x|x.at==f.now&&f.stamp.tick==f.now&&f.own_pages>0)else{
            if protect||!economy{self.reset(f.now);}
            if self.cleanup.is_some_and(|(_,_,last)|f.now.saturating_sub(last)>150){self.cleanup=None;}
            self.rebuild_regions(f,None);return;
        };
        let Some(theater)=f.aux_production.theater.as_ref().filter(|t|t.at==f.now)else{
            self.cleanup=None;self.rebuild_regions(f,None);return;
        };
        // Reject fabricated, stale or contradictory metadata rather than
        // learning a raw id which was not positively visible this callback.
        if frame.sightings.len()>48||frame.sightings.iter().map(|s|s.contact.id).collect::<BTreeSet<_>>().len()!=frame.sightings.len()
            ||frame.sightings.iter().any(|s|s.owner==0||s.contact.id==0||s.contact.ty==0||s.contact.hp<=0
                ||s.contact.at.cell.0==0||f.own_handles.contains(&s.contact.id)||!theater.contacts.contains(&s.contact)){
            self.cleanup=None;self.rebuild_regions(f,None);return;
        }
        let complete=frame.complete&&theater.contacts_complete&&frame.sightings.len()==theater.contacts.len();
        self.observe_memory(f,frame,complete);
        self.rebuild_regions(f,Some(frame));
        let emergency=protect||!economy||theater.defense().is_some();
        if emergency{self.reset(f.now);return;}
        if !complete{self.cleanup=None;return;}
        let recent=self.memory.values().any(|m|f.now.saturating_sub(m.seen)<=1800);
        let core_points=theater.cores.iter().filter(|c|c.live(f)).map(|c|c.at.xy).collect::<Vec<_>>();
        let homes=homes(&core_points);
        if homes.is_empty(){self.reset(f.now);return;}
        if self.force_at.is_some_and(|t|f.now.saturating_sub(t)>FORCE_AGE){self.campaign=Campaign::default();self.force_at=None;self.cohort.clear();}
        let known_force=theater.force().is_some()
            &&theater.fighters.iter().all(|u|f.own_types.contains(&(u.id,u.ty))&&f.own_handles.contains(&u.id.native))
            &&self.cohort.iter().all(|old|!f.own_types.contains(old)||theater.fighters.iter().any(|u|(u.id,u.ty)==*old));
        if !known_force&&self.cohort.iter().any(|old|!f.own_types.contains(old)){
            // A completed own census disproves the older ready roster.
            self.reset(f.now);
            return;
        }
        if known_force{
            self.cohort=theater.fighters.iter().map(|u|(u.id,u.ty)).collect();
            let mut ready=theater.fighters.iter().filter(|u|u.domain==TargetDomain::Land&&u.hp>600
                &&f.auth.permits(u.id,Domain::Forces)).collect::<Vec<_>>();
            // Count the expedition, excluding at least two current healthy
            // idle donors for each spatially separated home cluster.
            let mut reserved=BTreeSet::new();
            for home in &homes{
                ready.sort_by_key(|u|(distance(u.at.xy,*home),u.id));
                let donors=ready.iter().filter(|u|u.idle&&distance(u.at.xy,*home)<=18&&!reserved.contains(&u.id))
                    .take(2).map(|u|u.id).collect::<Vec<_>>();
                if donors.len()<2{ready.clear();break;}
                reserved.extend(donors);
            }
            ready.retain(|u|!reserved.contains(&u.id));
            let coherent=ready.iter().map(|u|ready.iter().filter(|v|distance(u.at.xy,v.at.xy)<=20).count()).max().unwrap_or(0);
            let points=ready.iter().fold(0i64,|n,u|n.saturating_add(u.cost.saturating_mul(i64::from(u.hp))/1000)).clamp(0,i64::from(i32::MAX)) as i32;
            // Conservative *risk* proxy for the policy's battery input:
            // recent static/unknown building threats near the best current
            // objective, not a read of their operational or powered status.
            let objective=frame.sightings.iter().filter(|s|s.contact.building&&s.contact.domain==TargetDomain::Land)
                .min_by_key(|s|(self.pressure_near(s.contact.at.xy,f.now),s.kind.priority(),s.contact.id));
            let battery_risk=objective.map_or(0,|s|self.memory.values().filter(|m|m.sight.contact.building
                &&matches!(m.sight.kind,Kind::StaticThreat|Kind::Unknown)&&f.now.saturating_sub(m.seen)<=MOBILE_AGE
                &&distance(m.sight.contact.at.xy,s.contact.at.xy)<=REGION).count().min(4));
            self.campaign.update(f.now,Picture{has_known_opponent:recent,economy_works:economy,
                economy_surplus:f.cash>=7000&&f.assets.iter().filter(|a|a.role==Role::Truck).count()>=2,
                emergency:false,attack_members:ready.len(),coherent_members:coherent,attack_points:points,
                // Artillery and advanced-production facts remain unknown.
                live_batteries:battery_risk,can_standoff:false,advanced_available:false});
            self.force_at=Some(f.now);
        }
        let phase=self.campaign.phase();
        let mut d=Directive::hold(f.now,phase);
        if self.force_at.is_none_or(|t|f.now.saturating_sub(t)>FORCE_AGE){self.cleanup=None;self.directive=Some(d);return;}
        let live_land=|s:&Sight|f.front.as_ref().is_none_or(|front|front.contacts.iter().any(|&c|s.matches(c)));
        let mut targets=frame.sightings.iter().copied().filter(|s|s.contact.domain==TargetDomain::Land&&s.contact.building&&live_land(s))
            .collect::<Vec<_>>();
        targets.sort_by_key(|s|(self.pressure_near(s.contact.at.xy,f.now),
            self.regions.get(&region(s.contact.at.xy)).copied().unwrap_or_default().caution(),s.kind.priority(),s.contact.id));
        d.targets=targets.iter().map(|s|s.key()).collect();
        d.owners=targets.iter().map(|s|(s.key(),s.owner)).collect();
        d.size=self.campaign.wanted().clamp(7,16);
        d.minimum=7;
        d.mode=match phase{Phase::Contain|Phase::Stockpile=>Mode::Stage,Phase::Commit=>Mode::Commit,_=>Mode::Hold};
        if d.targets.is_empty(){d.mode=Mode::Hold;}
        // Opportunistic regional cleanup, NOT a declaration that the enemy
        // has lost. Each chosen site's 24-cell ring is small, ground-only,
        // positively non-shooting and not covered by remembered pressure.
        // Unrelated visible armies further away need not paralyse a small
        // safe expedition, but cleanup cannot replace a primary staging
        // or committing wave unless the whole visible list is soft.
        let mut soft=frame.sightings.iter().copied().filter(|s|s.kind.soft()&&s.contact.domain==TargetDomain::Land&&live_land(s)
            &&self.production_seen.contains_key(&s.owner)&&self.pressure_near(s.contact.at.xy,f.now)==0
            &&frame.sightings.iter().filter(|v|distance(v.contact.at.xy,s.contact.at.xy)<=REGION).count()<=4
            &&frame.sightings.iter().filter(|v|distance(v.contact.at.xy,s.contact.at.xy)<=REGION)
                .all(|v|v.kind.soft()&&v.contact.domain==TargetDomain::Land)).collect::<Vec<_>>();
        soft.sort_by_key(|s|(s.kind.priority(),s.contact.id));
        let whole_soft=frame.sightings.len()<=4&&soft.len()==frame.sightings.len();
        if !matches!(phase,Phase::Refit)&&!soft.is_empty()&&(d.mode==Mode::Hold||whole_soft){
            let s=soft[0];let key=(s.contact.id,s.contact.ty,s.owner);
            let since=self.cleanup.filter(|(old,_,last)|*old==key&&f.now>*last&&f.now-*last<=150).map_or(f.now,|(_,since,_)|since);
            self.cleanup=Some((key,since,f.now));
            if f.now.saturating_sub(since)>=CLEANUP_DWELL{
                d.mode=Mode::Cleanup;d.targets=vec![s.key()];d.owners=BTreeMap::from([(s.key(),s.owner)]);d.size=4;d.minimum=3;
            }
        }else{self.cleanup=None;}
        if refitting{d.mode=Mode::Hold;d.targets.clear();d.owners.clear();self.cleanup=None;}
        self.directive=Some(d);
    }
    fn reset(&mut self,now:Tick){
        self.campaign=Campaign::default();self.force_at=None;self.cohort.clear();self.cleanup=None;
        self.directive=Some(Directive::hold(now,Phase::Contest));
    }
    pub(super) fn directive(&self,now:Tick)->Option<Directive>{
        if !self.enabled{return None;}
        Some(self.directive.as_ref().filter(|d|d.at==now).cloned().unwrap_or_else(||Directive::hold(now,self.campaign.phase())))
    }
    fn recon_sites(&self,now:Tick)->Vec<Post>{
        let mut sites=self.memory.values().filter(|m|m.sight.contact.building&&now>=m.seen&&now-m.seen>=300)
            .map(|m|(m.seen,m.sight.contact.at)).collect::<Vec<_>>();
        sites.sort_by_key(|(seen,p)|(*seen,p.cell));
        // After a cooldown, revisit a previous production/defence coordinate
        // even if the earlier local origin was empty. No old object handle;
        // a newly visible building starts an ordinary current campaign again.
        let mut out=sites.into_iter().take(8).map(|(_,p)|p).collect::<Vec<_>>();
        let mut rechecks=self.rechecks.values().filter(|s|now>=s.checked&&now-s.checked>=RECHECK_AGE
            &&now>=s.source_seen&&now-s.source_seen<STATIC_AGE).collect::<Vec<_>>();
        rechecks.sort_by_key(|s|(s.checked,s.post.cell));
        for s in rechecks{
            if out.len()>=8{break;}
            if !out.contains(&s.post){out.push(s.post);}
        }
        out
    }
}
impl Runtime{
    pub fn campaign_directive(&self,now:Tick)->Option<Directive>{self.campaign.directive(now)}
    pub fn campaign_regions(&self)->&BTreeMap<(u16,u16),Region>{&self.campaign.regions}
    pub fn campaign_recon_sites(&self,now:Tick)->Vec<Post>{
        let recent=self.long_game_recent(now);let peers=self.long_game_land_peers(now);
        self.campaign.recon_sites(now).into_iter().filter(|&p|
            !super::long_game::near(&recent,p)&&!super::long_game::near(&peers,p)).collect()
    }
}

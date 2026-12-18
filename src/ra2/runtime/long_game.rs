//! M19: bounded long-game evidence and reversible reserve recovery.
//! Ore panels measure the same visible mineral cells, not map-wide ore or income.
//! Coordinate coverage is separate from active claims and failed attempts.
use super::{Asset,HostSnapshot,Order,Report,Role,Runtime,front::rotation::Post,
    mobility::{self as m,TargetDomain},theater::{self as t,Core,Fighter}};
use crate::{core::*,ra2::{CellKey,l0::{plan_policy::BuildPlanItem as Item,campaign_policy::Phase}}};
use std::collections::{BTreeMap,BTreeSet};

const SAMPLE_GAP:Tick=300;
const RETRY:Tick=120;
const FRESH:Tick=900;
const RESEED:Tick=3600;
const MAX_BAYS:usize=8;
const MAX_COVERAGE:usize=256;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Bay{pub id:ActorId,pub ty:i64,pub cell:CellKey}
impl Bay{
    fn from_asset(a:&Asset)->Option<Self>{
        (a.ready&&a.role==Role::Building(Item::Refinery)).then_some(Self{id:a.id,ty:a.ty,cell:a.cell})
    }
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct OreProbe{
    pub bay:Bay,
    /// None on seed; otherwise exact same native movement component.
    pub context:Option<(i64,i64)>, // miner type, zone id
    pub points:Vec<Post>,
    /// Other live panels' exact cells are unavailable to a new seed.
    pub excluded:Vec<CellKey>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct OreRow{pub at:Post,pub amount:i64}
#[derive(Clone,Debug)]
pub struct OrePanel{
    pub at:Tick,pub bay:Bay,pub center:Post,pub miner_ty:i64,pub zone:i64,
    /// True only if every selected cell has a positive current-sight read.
    /// A complete panel is not a complete ore census.
    pub complete:bool,pub rows:Vec<OreRow>,
}
impl OrePanel{
    fn valid(&self,now:Tick,probe:&OreProbe)->bool{
        self.at==now&&self.bay==probe.bay&&self.center.cell==self.bay.cell&&self.complete&&self.miner_ty!=0&&self.zone>0
            &&(8..=24).contains(&self.rows.len())
            &&self.rows.iter().all(|r|r.at.cell.0!=0&&m::distance(r.at,self.center)<=24&&(0..=1_000_000).contains(&r.amount))
            &&self.rows.iter().map(|r|r.at.cell).collect::<BTreeSet<_>>().len()==self.rows.len()
            &&self.rows.iter().map(|r|r.at.xy).collect::<BTreeSet<_>>().len()==self.rows.len()
            &&match probe.context{
                None=>probe.points.is_empty()&&self.rows.iter().all(|r|r.amount>0&&!probe.excluded.contains(&r.at.cell)),
                Some(ctx)=>ctx==(self.miner_ty,self.zone)&&self.rows.iter().map(|r|r.at).eq(probe.points.iter().copied()),
            }
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum OreStatus{Unknown,Stable,Declining,Depleted}
#[derive(Clone,Debug)]
struct Panel{
    bay:Bay,context:(i64,i64),points:Vec<Post>,next_seed:Tick,last:Tick,baseline:i64,amount:i64,low:u8,
}
impl Panel{
    fn status(&self,now:Tick)->OreStatus{
        if now<self.last||now-self.last>FRESH{return OreStatus::Unknown;}
        if self.low>=2&&self.amount.saturating_mul(4)<=self.baseline{OreStatus::Depleted}
        else if self.amount.saturating_mul(2)<=self.baseline{OreStatus::Declining}
        else{OreStatus::Stable}
    }
}
#[derive(Default)]
pub struct OreLedger{
    live:Vec<Bay>,panels:BTreeMap<ActorId,Panel>,attempts:BTreeMap<ActorId,Tick>,
}
impl OreLedger{
    pub fn sync(&mut self,assets:&[Asset]){
        let before=std::mem::take(&mut self.live);
        self.live=assets.iter().filter_map(Bay::from_asset).collect();
        self.live.sort_by_key(|b|b.id);
        self.panels.retain(|_,p|self.live.contains(&p.bay));
        self.attempts.retain(|id,_|self.live.iter().any(|b|b.id==*id&&before.contains(b)));
        // A new incarnation/type/location never inherits an old baseline.
    }
    pub fn probe(&self,now:Tick)->Option<OreProbe>{
        let bay=*self.live.iter().take(MAX_BAYS).filter(|b|{
            self.attempts.get(&b.id).is_none_or(|t|now>=*t&&now-*t>=RETRY)
                &&self.panels.get(&b.id).is_none_or(|p|now>=p.last&&now-p.last>=SAMPLE_GAP)
        }).min_by_key(|b|(self.attempts.get(&b.id).copied().unwrap_or(0),
            self.panels.get(&b.id).map_or(0,|p|p.last),b.id))?;
        let old=self.panels.get(&bay.id).filter(|p|now<p.next_seed);
        let excluded=if old.is_none(){self.panels.values().filter(|p|p.bay.id!=bay.id)
            .flat_map(|p|p.points.iter().map(|p|p.cell)).collect()}else{vec![]};
        Some(OreProbe{bay,context:old.map(|p|p.context),points:old.map_or_else(Vec::new,|p|p.points.clone()),excluded})
    }
    /// A missing/partial response consumes only a scheduling attempt.
    /// It neither extends freshness nor increments depletion confidence.
    pub fn observe(&mut self,now:Tick,probe:&OreProbe,panel:Option<&OrePanel>)->bool{
        if self.probe(now).as_ref()!=Some(probe){return false;}
        self.attempts.insert(probe.bay.id,now);
        // A failed reseed must not permanently prevent reviewing the old
        // exact panel. Try a new positive sample again after a bounded gap.
        if probe.context.is_none(){if let Some(p)=self.panels.get_mut(&probe.bay.id){p.next_seed=now.saturating_add(FRESH);}}
        let Some(q)=panel.filter(|q|q.valid(now,probe))else{return false;};
        let amount=q.rows.iter().map(|r|r.amount).sum::<i64>();
        if probe.context.is_none(){
            self.panels.insert(q.bay.id,Panel{bay:q.bay,context:(q.miner_ty,q.zone),
                points:q.rows.iter().map(|r|r.at).collect(),next_seed:now.saturating_add(RESEED),last:now,baseline:amount,amount,low:0});
        }else if let Some(p)=self.panels.get_mut(&q.bay.id){
            // Two spaced successful low readings, not a single empty query.
            if amount.saturating_mul(4)<=p.baseline{
                p.low=if now.saturating_sub(p.last)>FRESH{1}else{p.low.saturating_add(1)};
            }else{p.low=0;}
            p.last=now;p.amount=amount;
        }else{return false;}
        true
    }
    pub fn status(&self,now:Tick)->Vec<(Bay,OreStatus)>{
        self.live.iter().map(|b|(*b,self.panels.get(&b.id).map_or(OreStatus::Unknown,|p|p.status(now)))).collect()
    }
    pub fn depleted(&self,now:Tick)->bool{
        !self.live.is_empty()&&self.live.len()<=MAX_BAYS&&self.live.iter().all(|b|
            self.panels.get(&b.id).is_some_and(|p|p.status(now)==OreStatus::Depleted))
    }
}

#[derive(Default)]
pub struct Coverage{rows:BTreeMap<CellKey,(Post,Tick)>}
impl Coverage{
    pub fn observe(&mut self,now:Tick,sight:&[Post]){
        self.rows.retain(|_,(_,at)|now>=*at&&now-*at<=FRESH);
        for &p in sight.iter().take(48).filter(|p|p.cell.0!=0){
            self.rows.insert(p.cell,(p,now));
        }
        while self.rows.len()>MAX_COVERAGE{
            if let Some(k)=self.rows.iter().min_by_key(|(cell,(_,at))|(*at,**cell)).map(|(k,_)|*k){
                self.rows.remove(&k);
            }else{break;}
        }
    }
    pub fn recent(&self,now:Tick)->Vec<Post>{
        self.rows.values().filter(|(_,at)|now>=*at&&now-*at<=FRESH).map(|(p,_)|*p).collect()
    }
}
/// Radius is a scheduling exclusion only. It never marks surrounding fog visible.
pub fn near(points:&[Post],p:Post)->bool{points.iter().any(|&q|m::distance(q,p)<=3)}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Regroup{pub at:Tick,pub actor:Fighter,pub home:Core,pub post:Post}
impl Regroup{
    pub fn admits(self,t:&t::Frame)->bool{
        let u=self.actor;
        self.at==t.at&&t.contacts_complete&&t.force().is_some()&&t.cores.contains(&self.home)
            &&self.home.important()&&t.fighters.contains(&u)&&u.domain==TargetDomain::Land
            &&u.idle&&!u.attacking&&u.hp>=400&&u.hp<=1000
            &&t.cores.iter().filter(|c|c.important()).all(|c|m::distance(u.at,c.at)>18)
            &&(19..=64).contains(&m::distance(u.at,self.home.at))
            &&(1..=4).contains(&m::distance(u.at,self.post))
            &&m::distance(self.post,self.home.at)<m::distance(u.at,self.home.at)
            &&t.contacts.iter().all(|c|c.hp>0&&c.id!=0&&c.ty!=0
                &&[u.at,self.post,self.home.at].into_iter().all(|p|m::distance(p,c.at)>24))
            &&t.defense().is_none()
    }
}
pub fn reserves(t:&t::Frame,home:Core,auth:&Authority)->usize{
    t.fighters.iter().filter(|u|u.domain==TargetDomain::Land&&u.hp>=800&&u.idle
        &&!u.attacking&&auth.permits(u.id,Domain::Forces)&&m::distance(u.at,home.at)<=18).count()
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Posture{Hold,Recovery,Refit,Rally,Campaign,Search,Conserve}
#[derive(Clone,Debug,Default)]
pub struct Frame{
    pub at:Tick,
    pub ore_probe:Option<OreProbe>,pub ore:Option<OrePanel>,
    /// Only native-positive current coordinates, not attempted objectives.
    pub sight:Vec<Post>,
    pub regroup:Option<Regroup>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum RegroupResult{Arrived,AuthorityOrIdentityLost,Threatened,TimedOutUnknown,NotSubmitted}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct RegroupOutcome{pub sent:Tick,pub at:Tick,pub actor:ActorId,pub ty:i64,pub post:Post,pub result:RegroupResult}
#[derive(Clone,Copy)]
struct Leg{q:Regroup,task:TaskId,sent:Tick}
#[derive(Default)]
pub(super) struct State{
    ore:OreLedger,pub(super) coverage:Coverage,posture:Option<(Tick,Posture)>,
    active:Option<Leg>,retry:BTreeMap<ActorId,Tick>,outcomes:Vec<RegroupOutcome>,
}
impl State{
    fn outcome(&mut self,q:Regroup,sent:Tick,at:Tick,result:RegroupResult){
        self.outcomes.push(RegroupOutcome{sent,at,actor:q.actor.id,ty:q.actor.ty,post:q.post,result});
        if self.outcomes.len()>16{self.outcomes.remove(0);}
    }
}
impl Runtime{
    pub fn long_game_regroup_outcomes(&self)->&[RegroupOutcome]{&self.long_game.outcomes}
    pub fn long_game_ore_probe(&self,assets:&[Asset],now:Tick)->Option<OreProbe>{
        // Read-only host scheduling sees the *current* ready bay set.
        let mut view=OreLedger{live:self.long_game.ore.live.clone(),panels:self.long_game.ore.panels.clone(),attempts:self.long_game.ore.attempts.clone()};
        view.sync(assets);view.probe(now)
    }
    pub fn long_game_ore_status(&self,now:Tick)->Vec<(Bay,OreStatus)>{self.long_game.ore.status(now)}
    pub fn long_game_ore_pressure(&self,now:Tick)->bool{self.long_game.ore.depleted(now)}
    pub(super) fn conserve_extra_miner(&self,f:&HostSnapshot)->bool{
        f.autonomous&&self.long_game.ore.depleted(f.now)
            // Fresh positive alternate stock defeats a depleted local sample.
            &&!self.ore_evidence(f).is_some_and(|e|e.lower_stock>=16)
            &&!f.aux_production.regional.as_ref().is_some_and(|r|r.valid(f)&&r.lower_stock>=16)
    }
    pub fn long_game_recent(&self,now:Tick)->Vec<Post>{self.long_game.coverage.recent(now)}
    fn ability_recon_claims(&self,now:Tick)->Vec<Post>{
        self.ability_watches().into_iter().filter(|w|now>=w.sent&&now-w.sent<=FRESH&&matches!(w.kind,super::ability::Kind::Recon|super::ability::Kind::Reveal))
            .flat_map(|w|w.cells.into_iter().chain(std::iter::once(w.center))).take(64).collect()
    }
    pub fn long_game_land_peers(&self,now:Tick)->Vec<Post>{
        self.mobility_patrol_goals(now).into_iter().map(|(_,p)|p).chain(self.ability_recon_claims(now)).collect()
    }
    pub fn long_game_sea_avoid(&self,now:Tick)->Vec<Post>{
        self.long_game_recent(now).into_iter().chain(self.combat_recon_goals()).chain(self.ability_recon_claims(now)).collect()
    }
    pub fn long_game_ability_avoid(&self,now:Tick)->Vec<Post>{
        self.long_game_recent(now).into_iter().chain(self.combat_recon_goals())
            .chain(self.mobility_patrol_goals(now).into_iter().map(|(_,p)|p)).collect()
    }
    pub fn long_game_priority(&self)->Vec<ActorId>{self.long_game.active.iter().map(|p|p.q.actor.id).collect()}
    pub fn long_game_posture(&self,now:Tick)->Posture{
        self.long_game.posture.filter(|(at,_)|now>=*at&&now-*at<=FRESH).map_or(Posture::Hold,|(_,p)|p)
    }
    pub(super) fn observe_long_game(&mut self,f:&HostSnapshot){
        if f.stamp.tick!=f.now||f.own_pages==0||!f.autonomous{return;}
        self.long_game.ore.sync(&f.assets);
        let frame=f.aux_production.long_game.as_ref().filter(|q|q.at==f.now);
        if let Some(q)=frame{
            if let Some(probe)=q.ore_probe.as_ref().filter(|p|f.own_types.contains(&(p.bay.id,p.bay.ty))){
                let panel=q.ore.as_ref().filter(|p|f.assets.iter().any(|a|a.role==Role::Truck&&a.ty==p.miner_ty
                    &&f.own_types.contains(&(a.id,a.ty))));
                self.long_game.ore.observe(f.now,probe,panel);
            }
            self.long_game.coverage.observe(f.now,&q.sight);
        }
        let t=f.aux_production.theater.as_ref().filter(|t|t.at==f.now&&t.contacts_complete&&t.force().is_some()
            &&t.cores.iter().all(|c|c.live(f))&&t.fighters.iter().all(|u|f.own_types.contains(&(u.id,u.ty))));
        let Some(t)=t else{return;}; // no strategic transition from a partial scene
        let directive=self.campaign_directive(f.now);
        let safe_home=t.cores.iter().any(|c|c.important())&&t.defense().is_none();
        let mode=if self.strategy.recovery_spending()||self.strategy.protecting_base()||!safe_home{Posture::Recovery}
        else if self.strategy.rebuilding_force()||directive.as_ref().is_some_and(|d|d.phase==Phase::Refit){Posture::Refit}
        else if directive.as_ref().is_some_and(|d|matches!(d.mode,super::campaign::Mode::Stage|super::campaign::Mode::Commit|super::campaign::Mode::Cleanup)){Posture::Campaign}
        else if t.cores.iter().any(|&c|c.important()&&reserves(t,c,&f.auth)<2)
            &&t.fighters.iter().any(|u|u.domain==TargetDomain::Land&&u.idle&&u.hp>=800
                &&t.cores.iter().filter(|c|c.important()).all(|c|m::distance(u.at,c.at)>18)){Posture::Rally}
        else if self.conserve_extra_miner(f){Posture::Conserve}
        else if t.contacts.is_empty(){Posture::Search}else{Posture::Hold};
        self.long_game.posture=Some((f.now,mode));
    }
    pub(super) fn long_game_step(&mut self,f:&HostSnapshot,allow:bool,sink:&mut impl CommandSink<Order>)->(Report,bool){
        let now=f.now;
        if f.stamp.tick!=now||f.own_pages==0||!f.autonomous{return(Report::Waiting,false);}
        let t=f.aux_production.theater.as_ref().filter(|t|t.at==now);
        self.long_game.retry.retain(|id,until|now<*until&&f.own_types.iter().any(|(a,_)|a==id));
        let mut report=Report::Waiting;
        if let Some(leg)=self.long_game.active{
            let q=leg.q;let id=q.actor.id;
            let current=t.and_then(|t|t.fighters.iter().find(|u|u.id==id&&u.ty==q.actor.ty));
            let permitted=self.l2.permits_revision(leg.task,1,id,Domain::Forces,&f.auth,now);
            let present=f.own_types.contains(&(id,q.actor.ty));
            let arrived=permitted&&present&&q.home.live(f)&&now>leg.sent&&current.is_some_and(|u|u.at==q.post&&u.idle)
                &&self.gateway.observe_reversible(id,leg.task,1,&Order::Regroup{q},now);
            let threatened=t.is_some_and(|t|t.defense().is_some()||t.contacts.iter().any(|c|c.hp>0
                &&[current.map_or(q.actor.at,|u|u.at),q.post,q.home.at].into_iter().any(|p|m::distance(p,c.at)<=24)));
            let mut end=None;
            if arrived{
                self.l2.observe(leg.task,Evidence::Satisfied,now);report=Report::Observed;end=Some(RegroupResult::Arrived);
            }else if !present||!q.home.live(f)||!f.auth.permits(id,Domain::Forces){
                self.l2.cancel(leg.task);end=Some(RegroupResult::AuthorityOrIdentityLost);
            }else if threatened{
                self.l2.cancel(leg.task);end=Some(RegroupResult::Threatened);
            }else if !permitted{
                self.l2.cancel(leg.task);
            }else{
                let evidence=current.map_or(Evidence::Unknown,|u|Evidence::Remaining(u64::from(m::distance(u.at,q.post))));
                self.l2.observe(leg.task,evidence,now);
            }
            if !self.l2.task(leg.task).is_some_and(|task|task.state.active()){
                self.l2.cancel(leg.task);self.long_game.active=None;
                self.long_game.outcome(q,leg.sent,now,end.unwrap_or(RegroupResult::TimedOutUnknown));
                self.long_game.retry.insert(id,now.saturating_add(if arrived{30}else{180}));
            }
        }
        if !allow||self.long_game.active.is_some()||self.long_game.posture.is_none_or(|(at,_)|at!=now)
            ||!matches!(self.long_game_posture(now),Posture::Refit|Posture::Rally){return(report,false);}
        let Some(t)=t else{return(report,false);};
        let Some(q)=f.aux_production.long_game.as_ref().filter(|f|f.at==now).and_then(|f|f.regroup)else{return(report,false);};
        let id=q.actor.id;
        if !q.admits(t)||!q.home.live(f)||!f.own_types.contains(&(id,q.actor.ty))
            ||id.session!=self.session||!f.auth.permits(id,Domain::Forces)
            ||self.specialist_blocked().contains(&id.native)||self.combat_priority().contains(&id)
            ||self.theater_priority().contains(&id)||self.mobility_priority().contains(&id)
            ||self.l2.holder(&Resource::Actor(id)).is_some()||self.long_game.retry.contains_key(&id)
            ||self.ability_hazards(now).iter().any(|h|h.conflicts(q.actor.at,q.post))
            ||self.long_game_posture(now)==Posture::Rally&&(q.actor.hp<800||reserves(t,q.home,&f.auth)>=2){return(report,false);}
        let order=Order::Regroup{q};
        let Ok(task)=self.l2.assign(TaskSpec{actor:id,domain:Domain::Forces,goal:order,
            claims:vec![Resource::Shared(format!("combat.post:{}",q.post.cell.0))],
            deadline:now.saturating_add(240),no_progress_limit:180},&f.auth,now)else{return(report,false);};
        let p=Proposal{task,revision:1,actor:id,domain:Domain::Forces,action:order};
        if self.gateway.submit(&self.l2,&f.auth,now,p,sink)==Submit::Submitted{
            self.long_game.active=Some(Leg{q,task,sent:now});(Report::Submitted,true)
        }else{
            self.l2.cancel(task);self.long_game.outcome(q,now,now,RegroupResult::NotSubmitted);
            self.long_game.retry.insert(id,now.saturating_add(90));(report,true)
        }
    }
}

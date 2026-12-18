//! M18 area evidence, advisory hazard windows and post-launch witnesses.
//! A complete visible query is not a complete enemy/allied census.
use super::{Kind,Quote};
use super::super::{HostSnapshot,Role,theater::Frame as Theater,mobility::{self as m,Contact},front::rotation::Post};
use crate::{core::*,ra2::l0::plan_policy::BuildPlanItem as Item};
use std::collections::{BTreeMap,BTreeSet};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Side{Own,Enemy,Other}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Class{Building,Vehicle,Infantry,Aircraft,Other}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Position{
    pub id:ActorId,pub ty:i64,pub at:Post,
    /// Only own native intent. A cell destination or resolved current local
    /// object is handled by the adapter; no foreign Mission/Target reads.
    pub target:i64,pub target_cell:Option<Post>,pub destination:i64,pub destination_cell:Option<Post>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Row{
    pub raw:i64,pub ty:i64,pub at:Post,pub side:Side,pub class:Class,pub own:Option<ActorId>,
    pub hp:i64,pub strength:i64,pub cost:i64,pub valuable:bool,
    pub immune:bool,pub mech:bool,pub attacking:bool,
}
impl Row{
    fn valid(self)->bool{self.raw!=0&&self.ty!=0&&self.at.cell.0!=0&&self.hp>0&&self.strength>0&&self.cost>=0
        &&(self.side==Side::Own)==self.own.is_some()&&self.own.is_none_or(|a|a.native==self.raw)}
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Profile{
    pub kind:Kind,
    /// Conservative current effect reach and larger friendly exclusion.
    pub reach:u16,pub guard:u16,pub hold:Tick,pub damage:i64,pub debit:i64,
    /// Explicit, sorted, bounded configured mobile payload.
    pub payload:Vec<(i64,u8)>,
}
impl Profile{
    pub fn valid(&self)->bool{
        if !(0..=10_000).contains(&self.debit)||self.reach==0||self.guard<self.reach||self.guard>32{return false;}
        if self.kind.destructive(){
            return self.guard>=self.reach.saturating_add(4)&&self.reach<=20&&(1..=50_000).contains(&self.damage)
                &&(300..=3600).contains(&self.hold)&&self.payload.is_empty();
        }
        match self.kind{
            Kind::Curtain=>self.reach==1&&self.guard==2&&self.hold==0&&self.payload.is_empty(),
            Kind::Shield=>self.reach<=16&&self.guard==self.reach&&self.hold==0&&self.payload.is_empty(),
            Kind::Reveal=>self.reach<=10&&self.guard==self.reach&&self.hold==0&&self.payload.is_empty(),
            Kind::Delivery=>self.reach==1&&self.guard==8&&self.hold==0
                &&!self.payload.is_empty()&&self.payload.len()<=3
                &&self.payload.windows(2).all(|w|w[0].0<w[1].0)
                &&self.payload.iter().all(|&(ty,n)|ty!=0&&(1..=3).contains(&n))
                &&self.payload.iter().map(|v|u16::from(v.1)).sum::<u16>()<=3,
            _=>false,
        }
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct CoreHealth{pub raw:i64,pub ty:i64,pub at:Post,pub hp:i64,pub strength:i64}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Proof{
    pub at:Tick,pub center:Post,pub profile:Profile,
    /// Both lists are current, exact, bounded. The own list covers all live
    /// on-map own actor identities, not just the combat roster.
    pub own:Vec<Position>,pub rows:Vec<Row>,
    pub visible_complete:bool,pub apron:bool,pub all_visible:bool,
    /// Positively non-visible cells (Prop::Revealed==0), never hidden objects.
    pub unseen:Vec<Post>,
    pub storm_clear:bool,
}
impl Proof{
    pub fn coherent(&self,f:&HostSnapshot,q:Quote,t:&Theater)->bool{
        self.at==f.now&&self.center==q.target&&self.profile.kind==q.kind&&self.profile.valid()
            &&f.own_pages>0&&self.visible_complete&&self.own.len()<=384&&self.rows.len()<=128
            &&self.own.iter().all(|o|o.at.cell.0!=0&&f.own_types.contains(&(o.id,o.ty)))
            &&self.own.iter().map(|o|(o.id,o.ty)).collect::<BTreeSet<_>>()==f.own_types.iter().copied().collect()
            &&self.own.len()==self.own.iter().map(|r|r.id).collect::<BTreeSet<_>>().len()
            &&self.rows.iter().all(|r|r.valid()&&r.own.is_none_or(|id|self.own.iter().any(|o|o.id==id&&o.ty==r.ty&&o.at==r.at)))
            &&self.rows.iter().map(|r|r.raw).collect::<BTreeSet<_>>().len()==self.rows.len()
            &&self.own.iter().filter(|o|m::distance(o.at,q.target)<=self.profile.guard)
                .all(|o|self.rows.iter().any(|r|r.own==Some(o.id)&&r.ty==o.ty&&r.at==o.at))
            &&self.rows.iter().filter(|r|r.side!=Side::Own).all(|r|!f.own_handles.contains(&r.raw))
            &&t.contacts.contains(&q.threat)
    }
    /// A bounded utility estimate. Does not predict native damage, actual
    /// capture, invulnerability or successful placement.
    pub fn score(&self,q:Quote,t:&Theater,protected:&BTreeSet<i64>)->Option<i64>{
        let p=&self.profile;
        if !p.valid()||q.target!=self.center||!self.visible_complete{return None;}
        let local=|r:&Row|m::distance(r.at,self.center)<=p.guard;
        let direct=|r:&Row|m::distance(r.at,self.center)<=p.reach;
        if p.kind.destructive(){
            if !self.apron||p.kind==Kind::Storm&&!self.storm_clear{return None;}
            // Includes ALL own actors, including non-combat units, and known
            // visible allied/neutral actors, with margin for buildings.
            if self.rows.iter().any(|r|local(r)&&(r.side!=Side::Enemy||protected.contains(&r.raw))
                ||r.side!=Side::Enemy&&r.class==Class::Building&&m::distance(r.at,self.center)<=p.guard.saturating_add(4)){
                return None;
            }
            let resolve=|raw:i64,cell:Option<Post>|cell.or_else(||self.own.iter().find(|o|o.id.native==raw).map(|o|o.at))
                .or_else(||self.rows.iter().find(|r|r.raw==raw).map(|r|r.at))
                .or_else(||t.contacts.iter().find(|c|c.id==raw).map(|c|c.at));
            // A current actor target or destination is only interpreted using
            // a positive cell encoding or a current typed observed identity.
            // An unresolved nonzero intent can be headed into the zone.
            if self.own.iter().any(|o|m::distance(o.at,self.center)<=p.guard
                ||[(o.target,o.target_cell),(o.destination,o.destination_cell)].into_iter().any(|(raw,cell)|
                    raw!=0&&resolve(raw,cell).is_none_or(|dest|m::distance(dest,self.center)<=p.guard
                        ||m::intersects(o.at,dest,self.center,(i32::from(p.guard)*3+1)/2)))){return None;}
            let primary=self.rows.iter().find(|r|r.raw==q.threat.id&&r.ty==q.threat.ty&&r.at==q.threat.at
                &&r.side==Side::Enemy&&!r.immune&&r.hp==q.threat.hp&&(r.class==Class::Building)==q.threat.building)?;
            if protected.contains(&primary.raw)||self.center!=primary.at{return None;}
            let eligible=|r:&Row|r.side==Side::Enemy&&!r.immune&&!protected.contains(&r.raw)&&direct(r);
            let units=self.rows.iter().filter(|r|eligible(r)).count();
            let value=self.rows.iter().filter(|r|eligible(r)).map(|r|{
                let hp=r.hp.min(r.strength).max(1);
                let weight=if r.class==Class::Building&&r.valuable{2}else{1};
                // Discount indirect neighbors: geometry is an upper envelope.
                r.cost.saturating_mul(weight).saturating_mul(50+50i64.saturating_mul(hp)/r.strength)/100
                    /if r.raw==primary.raw{1}else{3}
            }).fold(0,i64::saturating_add);
            if matches!(p.kind,Kind::Missile|Kind::Storm)
                &&(primary.class!=Class::Building||!primary.valuable&&units<3||value<1200){return None;}
            if p.kind==Kind::Mutator&&(primary.class!=Class::Infantry
                ||self.rows.iter().filter(|r|eligible(r)&&r.class==Class::Infantry).count()<3){return None;}
            if p.kind==Kind::Dominator&&units<3{return None;}
            return Some(2000+value.min(20_000));
        }
        match p.kind{
            Kind::Curtain=>{
                if !self.all_visible||!self.apron||self.rows.iter().any(|r|local(r)&&(r.side!=Side::Own||r.class==Class::Building)||r.class==Class::Building&&m::distance(r.at,self.center)<=p.guard.saturating_add(4)){return None;}
                // Native stock affects ALL occupants in its 3x3; refuse
                // organics, enemies, neutrals, uncertain ground or passengers.
                let mut n=0;let mut pressure=0;
                for r in self.rows.iter().filter(|r|direct(r)){
                    if r.side!=Side::Own||r.class!=Class::Vehicle||!r.mech||r.hp.saturating_mul(100)<r.strength.saturating_mul(35)
                        ||protected.contains(&r.raw){return None;}
                    n+=1;if r.attacking{pressure+=1;}
                }
                if n<2||pressure==0||!t.contacts.iter().any(|c|m::distance(c.at,self.center)<=8){return None;}
                Some(14_000+i64::from(n)*100)
            }
            Kind::Shield=>{
                let r=self.rows.iter().find(|r|r.own==Some(q.core.id)&&r.ty==q.core.ty&&r.at==q.core.at&&r.class==Class::Building)?;
                if self.center!=q.core.at||r.hp.saturating_mul(5)>r.strength
                    ||t.contacts.iter().filter(|c|m::distance(c.at,q.core.at)<=8).count()<2{return None;}
                Some(50_000)
            }
            Kind::Reveal=>{
                if self.center!=q.threat.at||!self.apron||self.unseen.is_empty()||self.unseen.len()>8
                    ||self.unseen.iter().map(|p|p.cell).collect::<BTreeSet<_>>().len()!=self.unseen.len()
                    ||self.unseen.iter().any(|c|c.cell.0==0||u32::from(c.xy.0.abs_diff(self.center.xy.0))+u32::from(c.xy.1.abs_diff(self.center.xy.1))>u32::from(p.reach)){return None;}
                Some(500+i64::try_from(self.unseen.len()).ok()?*60)
            }
            Kind::Delivery=>{
                if !self.apron||!t.contacts.iter().all(|c|m::distance(c.at,self.center)>8)
                    ||self.rows.iter().any(|r|m::distance(r.at,self.center)<=1||r.side==Side::Enemy&&local(r)){return None;}
                Some(12_000+i64::from(p.payload.iter().map(|&(_,n)|u16::from(n)).sum::<u16>())*50)
            }
            _=>None,
        }
    }
    pub fn valid(&self,q:Quote,f:&HostSnapshot,t:&Theater,protected:&BTreeSet<i64>)->bool{
        if !self.coherent(f,q,t)||self.score(q,t,protected).is_none(){return false;}
        match q.kind{
            Kind::Curtain=>self.rows.iter().filter(|r|m::distance(r.at,q.target)<=1)
                .all(|r|r.own.is_some_and(|id|f.auth.permits(id,Domain::Forces))),
            Kind::Shield=>matches!(q.core.role,Role::Yard)
                ||q.core.role==Role::Building(Item::Refinery)
                    &&f.assets.iter().filter(|a|a.ready&&a.role==Role::Building(Item::Refinery)).count()==1
                    &&t.cores.iter().any(|c|c.role==Role::Yard&&c.live(f)&&m::distance(c.at,q.core.at)<=12),
            Kind::Delivery=>(4..=12).contains(&m::distance(q.core.at,q.target))&&t.defense().is_some(),
            Kind::Reveal=>m::distance(q.core.at,q.target)<=32,
            _=>true,
        }
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Hazard{pub center:Post,pub radius:u16,pub until:Tick}
impl Hazard{
    pub fn conflicts(self,from:Post,to:Post)->bool{
        let a=m::distance(from,self.center);let b=m::distance(to,self.center);
        // Let an actor already caught in a warning zone move monotonically
        // away, not take an attack or an inward leg.
        if a<=self.radius||m::intersects(from,from,self.center,(i32::from(self.radius)*3+1)/2){
            let ax=i64::from(from.xy.0)-i64::from(self.center.xy.0);let ay=i64::from(from.xy.1)-i64::from(self.center.xy.1);
            let dx=i64::from(to.xy.0)-i64::from(from.xy.0);let dy=i64::from(to.xy.1)-i64::from(from.xy.1);
            return b<=a||ax*dx+ay*dy<0;
        }
        b<=self.radius||m::intersects(from,to,self.center,(i32::from(self.radius)*3+1)/2)
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Arrival{pub raw:i64,pub ty:i64,pub at:Post,pub class:Class}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct WatchRequest{
    pub sent:Tick,pub kind:Kind,pub center:Post,pub cells:Vec<Post>,
    pub payload:Vec<(i64,u8)>,pub reach:u16,
}
#[derive(Clone,Debug,Default)]
pub struct Sample{
    pub sent:Tick,pub at:Tick,pub visible_cells:Vec<Post>,pub arrivals:Vec<Arrival>,
    pub arrivals_complete:bool,pub contacts:Vec<Contact>,pub storm_active:Option<bool>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Effect{ActivationOnly,VisibilityGain(u8),LocalDamageObserved(u8),MatchedArrival(u8),LocalArrivalObserved(u8),StormObserved,Unverified}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Outcome{pub sent:Tick,pub launched:Tick,pub at:Tick,pub kind:Kind,pub center:Post,pub effect:Effect}
#[derive(Clone,Debug)]
pub(super) struct Watch{
    pub request:WatchRequest,pub launched:Tick,pub until:Tick,
    pub before:BTreeSet<i64>,pub arrivals_tracked:bool,pub targets:Vec<Row>,
}
impl Watch{
    pub(super) fn observe(&self,s:&Sample,now:Tick)->Option<Effect>{
        if s.sent!=self.request.sent||s.at!=now||now<=self.launched||now>self.until{return None;}
        let mut result=None;
        if matches!(self.request.kind,Kind::Reveal|Kind::Recon){
            let count=self.request.cells.iter().filter(|p|s.visible_cells.contains(p)).count();
            if count>0{result=Some(Effect::VisibilityGain(count.min(255) as u8));}
        }else if matches!(self.request.kind,Kind::Delivery|Kind::Paradrop)&&self.arrivals_tracked&&s.arrivals_complete{
            let mut counts=BTreeMap::<i64,usize>::new();let mut seen=BTreeSet::new();
            for a in s.arrivals.iter().filter(|a|!self.before.contains(&a.raw)&&m::distance(a.at,self.request.center)<=8){
                if a.raw!=0&&seen.insert(a.raw)&&(self.request.kind==Kind::Delivery||a.class==Class::Infantry){
                    *counts.entry(a.ty).or_default()+=1;
                }
            }
            let n=if self.request.kind==Kind::Delivery{
                self.request.payload.iter().all(|&(ty,n)|counts.get(&ty).copied()==Some(usize::from(n)))
                    .then_some(self.request.payload.iter().map(|&(_,n)|n).sum::<u8>())
            }else{let n:usize=counts.values().sum();(n>0).then_some(n.min(255) as u8)};
            if let Some(n)=n{result=Some(if self.request.kind==Kind::Delivery{Effect::MatchedArrival(n)}else{Effect::LocalArrivalObserved(n)});}
        }else if self.request.kind.destructive(){
            let count=self.targets.iter().filter(|r|s.contacts.iter().any(|c|
                c.id==r.raw&&c.ty==r.ty&&c.hp>0&&c.hp<r.hp&&m::distance(c.at,self.request.center)<=self.request.reach)).count();
            if count>0{result=Some(Effect::LocalDamageObserved(count.min(255) as u8));}
            else if self.request.kind==Kind::Storm&&s.storm_active==Some(true){result=Some(Effect::StormObserved);}
        }
        result
    }
}

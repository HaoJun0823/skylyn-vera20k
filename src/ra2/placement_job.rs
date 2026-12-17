//! Paid structure placement lifecycle, adapted from legacy build::SiteJob.
//! Pure state machine: no native command is issued here.
use crate::core::{ActorId,Tick};
use super::{production::{Ticket,ProductType},world::CellKey};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct PaidProduct {
    pub ticket:Ticket,pub factory:ActorId,pub entity:ActorId,pub product:ProductType,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct PlacementAttempt {
    pub paid:PaidProduct,pub cell:CellKey,pub sequence:u64,pub submitted_at:Tick,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum PlacementEffect { NoEffect, Placed(ActorId) }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct PlacementReceipt {
    pub attempt:PlacementAttempt,pub observed_at:Tick,pub effect:PlacementEffect,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum SitePhase { Search, WaitingForSpace, Awaiting(PlacementAttempt), Placed(ActorId) }

/// Host-certified terminal removal of a paid product, with no outstanding placement effect.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct RemovalReceipt {
    pub paid:PaidProduct,
    pub observed_at:Tick,
    pub settled_attempt:Option<PlacementAttempt>,
}
#[derive(Clone,Debug)]
pub struct SiteJob {
    pub paid:PaidProduct,pub phase:SitePhase,pub retry_at:Tick,
    next_sequence:u64,
    rejected:std::collections::BTreeSet<CellKey>,
}
impl SiteJob {
    pub fn new(paid:PaidProduct)->Self{
        Self{paid,phase:SitePhase::Search,retry_at:0,next_sequence:1,rejected:Default::default()}
    }
    pub fn candidate(&mut self,now:Tick,sites:&[super::l0::placement::SiteCandidate])->Option<CellKey>{
        if now<self.retry_at||matches!(self.phase,SitePhase::Awaiting(_)|SitePhase::Placed(_)){return None;}
        if let Some(s)=sites.iter().find(|s|!self.rejected.contains(&s.cell)
            &&s.native_legal.known()==Some(&true)&&s.exit_preserved.known()==Some(&true)){
            self.phase=SitePhase::Search;return Some(s.cell);
        }
        self.phase=SitePhase::WaitingForSpace;self.retry_at=now.saturating_add(150);
        self.rejected.clear();None
    }
    /// Record only after command submission has actually been attempted.
    /// A false immediate return is not proof of no effect.
    pub fn submitted(&mut self,cell:CellKey,now:Tick)->Option<PlacementAttempt>{
        if self.phase!=SitePhase::Search||now<self.retry_at||self.rejected.contains(&cell){return None;}
        let a=PlacementAttempt{paid:self.paid,cell,sequence:self.next_sequence,submitted_at:now};
        self.next_sequence=self.next_sequence.checked_add(1)?;
        self.phase=SitePhase::Awaiting(a);Some(a)
    }
    pub fn confirms_removal(&self,r:RemovalReceipt,submitted_at:Tick,now:Tick)->bool{
        if r.paid!=self.paid||r.observed_at<=submitted_at||r.observed_at>now{return false;}
        match self.phase{
            SitePhase::Placed(_)=>false,
            SitePhase::Awaiting(a)=>r.settled_attempt==Some(a)&&r.observed_at>a.submitted_at,
            _=>r.settled_attempt.is_none(),
        }
    }
    pub fn reconcile(&mut self,r:PlacementReceipt,now:Tick)->bool{
        let SitePhase::Awaiting(a)=self.phase else{return false;};
        if r.attempt!=a||r.observed_at<=a.submitted_at||r.observed_at>now{return false;}
        match r.effect{
            PlacementEffect::NoEffect=>{
                self.rejected.insert(a.cell);self.phase=SitePhase::Search;
                self.retry_at=now.saturating_add(16);
            }
            PlacementEffect::Placed(id) if id.session==a.paid.entity.session&&id!=a.paid.factory=>{
                self.phase=SitePhase::Placed(id);
            }
            _=>return false,
        }
        true
    }
}

/// Current verified native paid products and ranked site observations.
#[derive(Clone,Debug,Default)]
pub struct PlacementFrame {
    pub observed_at:Tick,
    pub ready:std::collections::BTreeMap<Ticket,PaidProduct>,
    pub sites:std::collections::BTreeMap<Ticket,Vec<super::l0::placement::SiteCandidate>>,
    pub receipts:std::collections::BTreeMap<Ticket,PlacementReceipt>,
    pub blocked:std::collections::BTreeMap<(Ticket,CellKey),BlockedSite>,
    pub removals:std::collections::BTreeMap<Ticket,RemovalReceipt>,
}

/// A native-verified evacuation post outside the proposed foundation.
#[derive(Clone,Debug)]
pub struct ExitPost {
    pub cell:CellKey,pub xy:(i32,i32),
    pub reachable:crate::core::Fact<bool>,
    pub outside:crate::core::Fact<bool>,
}
#[derive(Clone,Debug)]
pub struct BlockedSite {
    pub cell:CellKey,
    pub legal_after_clear:crate::core::Fact<bool>,
    pub occupants:std::collections::BTreeMap<ActorId,Vec<ExitPost>>,
}
/// Deterministic distinct posts; a missing feasible post blocks the whole
/// request. This is allocation, not a replacement for actor path planning.
pub fn evacuation(w:&super::world::World,site:&BlockedSite)
    ->Option<Vec<(ActorId,CellKey,(i32,i32))>>{
    if site.legal_after_clear.known()!=Some(&true)||site.occupants.is_empty(){return None;}
    let mut used=std::collections::BTreeSet::new();
    let mut result=Vec::new();
    for (&actor,posts) in &site.occupants{
        if !w.authority.permits(actor,crate::core::Domain::Forces){return None;}
        let unit=w.actors.get(&actor)?;
        let here=unit.xy?;
        if !unit.movement.known()?.contains(&super::world::Mode::Native){return None;}
        let p=posts.iter().filter(|p|p.reachable.known()==Some(&true)
            &&p.outside.known()==Some(&true)&&!used.contains(&p.cell))
            .min_by_key(|p|(i64::from(here.0).abs_diff(i64::from(p.xy.0))
                +i64::from(here.1).abs_diff(i64::from(p.xy.1)),p.cell))?;
        used.insert(p.cell);result.push((actor,p.cell,p.xy));
    }
    Some(result)
}

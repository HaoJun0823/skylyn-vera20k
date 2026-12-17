//! Expansion queries adapted from legacy assist/expand.rs.
use crate::core::{Fact,Tick,ActorId,Domain};
use super::world::{World,CellKey};
use std::collections::BTreeMap;
pub const EXPAND_MIN_CELLS:i32=10;
pub const EXPAND_SCAN_CELLS:i32=48;
pub const EXPAND_ORE_RING:i32=12;
pub const MCV_CLEARANCE_FRAMES:u64=240;
pub const YARD_COMMIT_FRAMES:u64=900;
fn cell_distance(a:(u16,u16),b:(u16,u16))->i32{
    i32::from(a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)))
}
pub fn expansion_progress(site:(u16,u16),best:(u16,u16),progress:u64,
    cell:(u16,u16),now:u64)->((u16,u16),u64) {
    if cell_distance(cell,site)<cell_distance(best,site){(cell,now)}else{(best,progress)}
}

pub fn maker_trip_stalled(now: u64, last_progress: u64) -> bool {
    now.saturating_sub(last_progress) >= 360
}

pub fn retry_blocked_site(now: u64, first_blocked: u64) -> bool {
    now.saturating_sub(first_blocked) < MCV_CLEARANCE_FRAMES
}

pub fn at_selected_site(cell: (u16, u16), site: Option<(u16, u16)>) -> bool {
    site.is_some_and(|site| cell_distance(cell, site) <= 2)
}

pub fn is_a_second_base_cell(home_cells: &[(u16, u16)], cell: (u16, u16)) -> bool {
    home_cells
        .iter()
        .all(|home| cell_distance(*home, cell) >= EXPAND_MIN_CELLS)
}

pub fn expansion_aim(
    known_ore: &std::collections::BTreeMap<(u16, u16), u8>,
    home: (u16, u16),
    home_cells: &[(u16, u16)],
) -> Option<(u16, u16)> {
    // The overlay grid knows hidden deposits. An honest player only knows
    // cells seen while visible; use the same last-seen survey as miner buying.
    // Prefer a substantial local seam over the first isolated ore tile on
    // the path. Each tile's cached stage estimates its remaining stock; live
    // hidden overlay data must never enter this estimate.
    known_ore.keys().copied()
        .filter(|cell| is_a_second_base_cell(home_cells, *cell))
        .filter_map(|cell| {
            let local_stock = (cell.0.saturating_sub(6)..=cell.0.saturating_add(6))
                .map(|x|known_ore.range((x,cell.1.saturating_sub(6))..=(x,cell.1.saturating_add(6)))
                    .map(|(_,stage)|u32::from(*stage)+1).fold(0u32,u32::saturating_add))
                .fold(0u32,u32::saturating_add);
            (local_stock >= 8).then_some((cell,local_stock))
        })
        .max_by_key(|(cell,stock)| (*stock,
            std::cmp::Reverse(cell_distance(*cell,home)),
            std::cmp::Reverse(*cell)))
        .map(|(cell,_)| cell)
}

#[derive(Clone,Debug)]
pub struct ExpansionPost {
    pub cell:CellKey,pub xy:(u16,u16),
    pub reachable:Fact<bool>,pub deployable:Fact<bool>,pub sustainable:Fact<bool>,
}
#[derive(Clone,Debug)]
pub struct ExpansionSurvey {
    pub observed_at:Tick,
    pub home:(u16,u16),
    pub bases:Vec<(u16,u16)>,
    pub known_ore:BTreeMap<(u16,u16),u8>,
    pub posts:BTreeMap<ActorId,Vec<ExpansionPost>>,
}
/// L0 candidate query: use only observed ore and positive per-maker facts.
/// A site is a candidate, not permission to deploy or buy a maker.
pub fn candidates(w:&World,maker:ActorId,s:&ExpansionSurvey)->Vec<ExpansionPost>{
    if s.observed_at!=w.tick||s.bases.is_empty()||!w.authority.permits(maker,Domain::Forces)
        ||!w.actors.contains_key(&maker){return vec![];}
    let Some(aim)=expansion_aim(&s.known_ore,s.home,&s.bases) else{return vec![];};
    let mut posts:Vec<_>=s.posts.get(&maker).into_iter().flatten().filter(|p|
        p.reachable.known()==Some(&true)&&p.deployable.known()==Some(&true)
        &&p.sustainable.known()==Some(&true)&&is_a_second_base_cell(&s.bases,p.xy)
        &&cell_distance(s.home,p.xy)<=EXPAND_SCAN_CELLS
        &&cell_distance(aim,p.xy)<=EXPAND_ORE_RING).cloned().collect();
    posts.sort_by_key(|p|(cell_distance(aim,p.xy),cell_distance(s.home,p.xy),p.cell));
    posts
}


/// Verified native conversion facts, distinct from speculative site ranking.
#[derive(Clone,Debug)]
pub struct DeployFrame {
    pub observed_at:Tick,
    pub makers:BTreeMap<ActorId,Fact<super::production::ProductType>>,
    pub admitted:BTreeMap<(ActorId,CellKey),Fact<bool>>,
    pub yards:BTreeMap<ActorId,Fact<super::production::ProductType>>,
    pub retired:BTreeMap<ActorId,Fact<bool>>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct DeployAttempt {
    pub maker:ActorId,pub site:CellKey,pub yard_type:super::production::ProductType,
    pub task:crate::core::TaskId,pub revision:u64,pub tick:Tick,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum DeployEffect { NoEffect, Converted(ActorId) }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct DeployReceipt {
    pub attempt:DeployAttempt,pub observed_at:Tick,pub effect:DeployEffect,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum DeploymentPhase { Travelling, Awaiting(DeployAttempt), Completed(ActorId), Paused }
#[derive(Clone,Debug)]
pub struct Deployment {
    pub maker:ActorId,pub site:CellKey,pub yard_type:super::production::ProductType,
    pub deadline:Tick,pub phase:DeploymentPhase,pub retry_at:Tick,pub cancel_after_settlement:bool,
}
impl Deployment {
    pub fn new(maker:ActorId,site:CellKey,yard_type:super::production::ProductType,deadline:Tick)->Self{
        Self{maker,site,yard_type,deadline,phase:DeploymentPhase::Travelling,retry_at:0,cancel_after_settlement:false}
    }
    /// Prepare a request, not a native submission. The caller must retain
    /// the task lease and record the attempt only after gateway submission.
    pub fn proposal(&self,w:&World,f:&DeployFrame,task:crate::core::TaskId,revision:u64)->Option<DeployAttempt>{
        if self.phase!=DeploymentPhase::Travelling||w.tick>=self.deadline||w.tick<self.retry_at
            ||f.observed_at!=w.tick||!w.authority.permits(self.maker,Domain::Forces)
            ||f.makers.get(&self.maker).and_then(Fact::known)!=Some(&self.yard_type)
            ||f.admitted.get(&(self.maker,self.site)).and_then(Fact::known)!=Some(&true)
            ||w.actors.get(&self.maker)?.position.known()!=Some(&self.site){return None;}
        Some(DeployAttempt{maker:self.maker,site:self.site,yard_type:self.yard_type,task,revision,tick:w.tick})
    }
    pub fn record(&mut self,a:DeployAttempt)->bool{
        if self.phase!=DeploymentPhase::Travelling||a.maker!=self.maker||a.site!=self.site
            ||a.yard_type!=self.yard_type||a.tick>=self.deadline||a.tick<self.retry_at{return false;}
        self.phase=DeploymentPhase::Awaiting(a);true
    }
    /// A review-invalidated deployment is removable only after its in-flight
    /// native effect has reached a terminal, positively observed state.
    pub fn retire_after_review(&self) -> bool {
        self.cancel_after_settlement
            && matches!(self.phase, DeploymentPhase::Paused | DeploymentPhase::Completed(_))
    }
    /// Settle even after authority revocation; settlement grants no new authority.
    /// Reject contradictory effects before filtering successor facts.
    pub fn settle(&mut self,now:Tick,f:&DeployFrame,receipts:&[DeployReceipt])->bool{
        let DeploymentPhase::Awaiting(a)=self.phase else{return false;};
        if f.observed_at!=now{return false;}
        let mut matches=receipts.iter().filter(|r|r.attempt==a&&r.observed_at>a.tick&&r.observed_at<=now);
        let Some(first)=matches.next() else{return false;};
        if !matches.all(|r|r.effect==first.effect){return false;}
        match first.effect{
            DeployEffect::NoEffect=>{
                if f.makers.get(&self.maker).and_then(Fact::known)!=Some(&self.yard_type)
                    ||f.retired.get(&self.maker).and_then(Fact::known)!=Some(&false){return false;}
                self.retry_at=now.saturating_add(60);
                self.phase=if self.cancel_after_settlement||now>=self.deadline{DeploymentPhase::Paused}else{DeploymentPhase::Travelling};
            }
            DeployEffect::Converted(id)=>{
                if id==self.maker||id.session!=self.maker.session
                    ||f.retired.get(&self.maker).and_then(Fact::known)!=Some(&true)
                    ||f.yards.get(&id).and_then(Fact::known)!=Some(&self.yard_type){return false;}
                self.phase=DeploymentPhase::Completed(id);
            }
        }
        true
    }
}
/// Conversion stance follows the successor identity, not the retired maker.
#[derive(Default)]
pub struct YardCommitments {until:BTreeMap<ActorId,Tick>}
impl YardCommitments{
    pub fn protect(&mut self,yard:ActorId,now:Tick){
        let until=now.saturating_add(YARD_COMMIT_FRAMES);
        self.until.entry(yard).and_modify(|t|*t=(*t).max(until)).or_insert(until);
    }
    pub fn committed(&self,yard:ActorId,now:Tick)->bool{
        self.until.get(&yard).is_some_and(|&t|now<t)
    }
    pub fn expire(&mut self,now:Tick){self.until.retain(|_,t|*t>now);}
}


#[cfg(test)]
mod deployment_review_tests {
    use super::*;

    fn attempt() -> DeployAttempt {
        DeployAttempt {
            maker: ActorId { session: 1, native: 7, incarnation: 1 },
            site: CellKey(99),
            yard_type: 42,
            task: crate::core::TaskId(5),
            revision: 3,
            tick: 10,
        }
    }

    fn frame(now: Tick, maker: ActorId, yard: Option<ActorId>, retired: bool) -> DeployFrame {
        let mut makers = BTreeMap::new();
        makers.insert(maker, Fact::Known(42));
        let mut retired_facts = BTreeMap::new();
        retired_facts.insert(maker, Fact::Known(retired));
        let mut yards = BTreeMap::new();
        if let Some(yard) = yard { yards.insert(yard, Fact::Known(42)); }
        DeployFrame {
            observed_at: now,
            makers,
            admitted: BTreeMap::new(),
            yards,
            retired: retired_facts,
        }
    }

    #[test]
    fn invalidated_awaiting_deploy_keeps_receipt_until_no_effect_then_pauses() {
        let a = attempt();
        let mut deployment = Deployment::new(a.maker, a.site, a.yard_type, 100);
        assert!(deployment.record(a));
        deployment.cancel_after_settlement = true;
        let receipt = DeployReceipt { attempt: a, observed_at: 11, effect: DeployEffect::NoEffect };
        assert!(deployment.settle(11, &frame(11, a.maker, None, false), &[receipt]));
        assert_eq!(deployment.phase, DeploymentPhase::Paused);
        assert!(deployment.cancel_after_settlement);
    }

    #[test]
    fn invalidated_awaiting_deploy_still_accepts_confirmed_conversion() {
        let a = attempt();
        let yard = ActorId { session: 1, native: 8, incarnation: 1 };
        let mut deployment = Deployment::new(a.maker, a.site, a.yard_type, 100);
        assert!(deployment.record(a));
        deployment.cancel_after_settlement = true;
        let receipt = DeployReceipt { attempt: a, observed_at: 11, effect: DeployEffect::Converted(yard) };
        let mut f = frame(11, a.maker, Some(yard), true);
        f.makers.insert(a.maker, Fact::Known(42));
        assert!(deployment.settle(11, &f, &[receipt]));
        assert_eq!(deployment.phase, DeploymentPhase::Completed(yard));
    }

    #[test]
    fn review_invalidated_deployment_retires_only_after_terminal_receipt() {
        let a = attempt();
        let mut deployment = Deployment::new(a.maker, a.site, a.yard_type, 100);
        assert!(!deployment.retire_after_review());
        assert!(deployment.record(a));
        deployment.cancel_after_settlement = true;
        assert!(!deployment.retire_after_review());

        let yard = ActorId { session: 1, native: 8, incarnation: 1 };
        let receipt = DeployReceipt {
            attempt: a, observed_at: 11, effect: DeployEffect::Converted(yard),
        };
        let f = frame(11, a.maker, Some(yard), true);
        assert!(deployment.settle(11, &f, &[receipt]));
        assert!(deployment.retire_after_review());
    }

}

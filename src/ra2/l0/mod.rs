pub mod opening;
pub mod facility_policy;
pub mod strategic_buildings;
pub mod build_policy;
pub mod build_candidates;
pub mod construction_policy;
pub mod readiness_policy;
pub mod mobilization_policy;
pub mod combination_policy;
pub mod convergence_policy;
pub mod army_policy;
pub mod pilot_policy;
pub mod recycle_policy;
pub mod fallback_policy;
pub mod task_receipt_policy;
pub mod capability_receipt_policy;
pub mod terrain_policy;
pub mod doctrine_policy;
pub mod strategic_board_policy;
pub mod recon_policy;
pub mod strategy_policy;
pub mod campaign_policy;
pub mod assault_policy;
pub mod advance_policy;
pub mod ordinary_policy;
pub mod asset_policy;
pub mod asset_recovery_policy;
pub mod safety_policy;
pub mod orders_policy;
pub mod intelligence_policy;
pub mod perf_policy;
pub mod plan_policy;
pub mod expansion_policy;
pub mod special_buildings;
pub mod defense;
pub mod fortification;
pub mod walls;
pub mod technology;
pub mod combat;
pub mod tactical;
pub mod escort;
pub mod legacy_timing;
pub mod ore;
pub mod investment;
pub mod navigation;
pub mod graph;
pub mod economy;
pub mod finance;
pub mod mining;
pub mod roles;
pub mod role_table;

use crate::core::{ActorId, Domain, Fact};
use crate::ra2::world::{Goal, Mode, World};
use std::collections::BTreeSet;

/// Minimal interpreter of the host's observed mobility facts. An unknown
/// compiled speed or missing category is not a fabricated movement method.
pub fn native_mobility(category_mobile: Option<bool>, speed: Option<i64>) -> Fact<BTreeSet<Mode>> {
    match (category_mobile, speed) {
        (Some(false), _) | (Some(true), Some(0)) => Fact::Known(BTreeSet::new()),
        (Some(true), Some(n)) if n > 0 => Fact::Known(BTreeSet::from([Mode::Native])),
        _ => Fact::Unknown,
    }
}
pub fn distance(a: (i32, i32), b: (i32, i32)) -> u64 {
    u64::from(a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub actor: ActorId,
    pub estimated_distance: u64,
}
/// L0 provides candidates and estimates, not resource reservations or routes.
/// It never aggregates group members' capabilities.
pub fn movement_candidates(world: &World, goal: &Goal, candidates: &[ActorId]) -> Vec<Candidate> {
    let Goal::Reach { cell: _, xy } = goal else { return Vec::new(); };
    let mut result: Vec<_> = candidates
        .iter()
        .filter_map(|id| {
            let unit = world.actors.get(id)?;
            if !world.authority.permits(*id, Domain::Forces) || unit.position.known().is_none() {
                return None;
            }
            let modes = unit.movement.known()?;
            if modes.is_empty() {
                return None;
            }
            Some(Candidate {
                actor: *id,
                estimated_distance: unit.xy.map(|p| distance(p, *xy)).unwrap_or(u64::MAX),
            })
        })
        .collect();
    result.sort_by_key(|c| (c.estimated_distance, c.actor));
    result.dedup_by_key(|c| c.actor);
    result
}

/// Shared eligibility for L2: facts and explicit task target, not a strategy.
pub fn task_candidates(world: &World, goal: &Goal, candidates: &[ActorId]) -> Vec<Candidate> {
    use crate::ra2::combat::CombatFrame;
    let permitted:Vec<_>=candidates.iter().copied().filter(|&actor|
        (matches!(goal,Goal::Harvest{..}) || !crate::ra2::mining::service_blocked(world,actor))
        && !crate::ra2::transport::service_blocked(world,actor)).collect();
    let candidates=permitted.as_slice();
    match goal {
        Goal::Reach { .. } => movement_candidates(world, goal, candidates),
        Goal::Attack { target, .. } => {
            let Some(frame)=CombatFrame::current(world) else {return Vec::new();};
            let Some(xy)=frame.hostile_xy(*target) else {return Vec::new();};
            let mut result:Vec<_>=candidates.iter().filter_map(|&actor| {
                if !world.authority.permits(actor,Domain::Forces) {return None;}
                let own=world.actors.get(&actor)?;
                own.position.known()?;
                if frame.contact(actor,*target)?.compatible.known()!=Some(&true)
                    || crate::ra2::micro::permits_attack(world,actor,*target,false,false).is_err(){return None;}
                Some(Candidate{actor,estimated_distance:own.xy.map_or(u64::MAX,|p|distance(p,xy))})
            }).collect();
            result.sort_by_key(|c|(c.estimated_distance,c.actor));
            result.dedup_by_key(|c|c.actor);
            result
        }
        Goal::Escort {protectee,..}=> {
            let Some(frame)=CombatFrame::current(world) else {return Vec::new();};
            let Some(protected)=world.actors.get(protectee).filter(|f|f.position.known().is_some()) else {return Vec::new();};
            let Some(xy)=protected.xy else {return Vec::new();};
            let mut result:Vec<_>=candidates.iter().filter_map(|&actor| {
                if actor==*protectee || actor.session!=protectee.session
                    || !world.authority.permits(actor,Domain::Forces) {return None;}
                let own=world.actors.get(&actor)?;
                own.position.known()?;
                if !own.movement.known()?.contains(&Mode::Native)
                    || frame.actors.get(&actor)?.escort_supported.known()!=Some(&true) {return None;}
                Some(Candidate{actor,estimated_distance:own.xy.map_or(u64::MAX,|p|distance(p,xy))})
            }).collect();
            result.sort_by_key(|c|(c.estimated_distance,c.actor));
            result.dedup_by_key(|c|c.actor);
            result
        }
        Goal::Screen{target}=>{
            let mut result:Vec<_>=candidates.iter().copied().filter(|&a|matches!(crate::ra2::screen::choose(world,a,*target),crate::core::ActorOutput::Step(_)))
                .map(|actor|Candidate{actor,estimated_distance:world.actors.get(&actor).and_then(|u|u.xy)
                    .zip(world.actors.get(target).and_then(|u|u.xy)).map_or(u64::MAX,|(a,b)|distance(a,b))}).collect();
            result.sort_by_key(|c|(c.estimated_distance,c.actor));result.dedup_by_key(|c|c.actor);result
        }
        Goal::Breach{target}=>{
            let mut result:Vec<_>=candidates.iter().copied().filter(|&a|matches!(crate::ra2::breach::choose(world,a,*target),crate::core::ActorOutput::Step(_)))
                .map(|actor|Candidate{actor,estimated_distance:world.actors.get(&actor).and_then(|u|u.xy)
                    .zip(world.actors.get(target).and_then(|u|u.xy)).map_or(u64::MAX,|(a,b)|distance(a,b))}).collect();
            result.sort_by_key(|c|(c.estimated_distance,c.actor));result.dedup_by_key(|c|c.actor);result
        }
        Goal::Capture{target}=>{
            let mut result:Vec<_>=candidates.iter().copied().filter(|&a|crate::ra2::capture::eligible(world,a,*target))
                .map(|actor|Candidate{actor,estimated_distance:world.actors.get(&actor).and_then(|u|u.xy)
                    .zip(world.actors.get(target).and_then(|u|u.xy)).map_or(u64::MAX,|(a,b)|distance(a,b))}).collect();
            result.sort_by_key(|c|(c.estimated_distance,c.actor));result.dedup_by_key(|c|c.actor);result
        }
        Goal::Harvest{refinery,max_haul}=>{
            if *max_haul==0 {return Vec::new();}
            let mut result:Vec<_>=candidates.iter().filter_map(|&actor| {
                if !world.authority.permits(actor,Domain::Forces)
                    || !crate::ra2::mining::eligible(world,actor,*refinery) {return None;}
                let own=world.actors.get(&actor)?;
                own.position.known()?;
                let frame=crate::ra2::mining::MiningFrame::current(world)?;
                let (_,route)=frame.route(actor,*refinery)?;
                Some(Candidate{actor,estimated_distance:own.xy.map_or(u64::MAX,|p|distance(p,route.refinery_xy))})
            }).collect();
            result.sort_by_key(|c|(c.estimated_distance,c.actor));
            result.dedup_by_key(|c|c.actor);
            result
        }
        _=>Vec::new(),
    }
}

pub mod placement;

pub mod super_area;

pub mod shield;

pub mod chrono;

pub mod naval;

pub mod frontier;

pub mod site_risk;

pub mod maker_review;

pub mod siege_counter;

pub mod naval_purchase;

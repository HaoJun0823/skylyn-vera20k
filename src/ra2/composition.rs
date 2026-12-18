//! L1 composition policy, based on legacy assist/composition.rs.
//! Counts are observed combat roles, not raw vehicle/infantry categories.
use crate::core::{Fact,Tick};
use super::{economy::EconomicPolicy,world::World};
#[derive(Clone,Debug)]
pub struct CompositionFrame {
    pub observed_at:Tick,
    pub enemy_infantry:Fact<u64>,
    pub enemy_vehicles:Fact<u64>,
    pub miners:Fact<usize>,
}
pub fn armour_target(miners:usize)->usize{miners.div_ceil(2).clamp(2,6)}
pub fn mix_band(infantry:u64,vehicles:u64)->(usize,usize){
    let total=infantry.saturating_add(vehicles);
    if total==0{return (40,55);}
    let floor=25+(u128::from(infantry)*20/(u128::from(infantry)+u128::from(vehicles))) as usize;
    (floor,floor+15)
}
pub fn matchup_need(near:usize,far:usize,fighters:usize)->usize{
    if near==0{return far.min(2);}
    near.saturating_mul(2).clamp(2,(fighters/3+2).clamp(2,8))
}
pub fn air_stock_target(hulls:usize)->usize{
    match hulls{0..=1=>0,2..=3=>1,n=>(2+(n-4)/5).min(6)}
}
pub fn dominant_due(pool:usize,held:usize)->bool{
    pool>=5&&(held as u128)*100>=(pool as u128)*60
}
/// Explicit L1 opt-in: derive infantry demand from a requested total force
/// and the observed enemy mix. Never silently change an accepted L2 order.
pub fn mixed_policy(w:&World,total:usize,permit_ore_expansion:bool)->Option<EconomicPolicy>{
    let f=w.composition.as_ref().filter(|f|f.observed_at==w.tick)?;
    let (floor,_)=mix_band(*f.enemy_infantry.known()?,*f.enemy_vehicles.known()?);
    let infantry=((total as u128)*floor as u128).div_ceil(100) as usize;
    let ground=total.saturating_sub(infantry).max(armour_target(*f.miners.known()?).min(total));
    let infantry=total-ground;
    Some(EconomicPolicy{infantry_target:infantry,ground_combat_target:ground,permit_ore_expansion})
}

/// Fixed-point normalized role weights (0..=1000), in legacy ROLES order.
/// Scout and Support are not direct combat purchase gaps.
pub type Weights=[u16;7];
#[derive(Clone,Debug)]
pub struct RoleSurvey {
    pub observed_at:Tick,
    pub need:[i32;7],
    pub offers:std::collections::BTreeMap<super::production::ProductType,Weights>,
    pub held:std::collections::BTreeMap<super::production::ProductType,usize>,
    pub pool:usize,
}
pub fn best_gap(need:&[i32;7],weights:&Weights)->Option<(usize,u32)>{
    if weights.iter().any(|&v|v>1000){return None;}
    let mut best=None;
    for i in 0..5{
        if need[i]<=0||weights[i]<250{continue;}
        let score=u32::from(weights[i])*(need[i].min(3) as u32);
        if best.is_none_or(|(_,old)|score>old){best=Some((i,score));}
    }
    best
}
pub fn pending_role_discount(mut need:[i32;7],weights:&Weights)->Option<[i32;7]>{
    let (i,_)=best_gap(&need,weights)?;
    need[i]-=1;
    Some(need)
}
/// Rank only eligible offers already filtered by native buildability,
/// price, power and delivery support. Unknown weights are not counter proof.
pub fn counter_rank(w:&World,ty:super::production::ProductType)->Option<(bool,u32)>{
    let f=w.role_survey.as_ref().filter(|f|f.observed_at==w.tick)?;
    let (_,score)=best_gap(&f.need,f.offers.get(&ty)?)?;
    let held=*f.held.get(&ty)?;
    Some((!dominant_due(f.pool,held),score))
}

impl RoleSurvey {
    /// Construct the survey through L0's shared normalization, rather than
    /// requiring callers to hand-author normalized scores.
    pub fn from_raw(observed_at:Tick,need:[i32;7],
        raw:&std::collections::BTreeMap<super::production::ProductType,super::l0::role_table::RawRoleProfile>,
        held:std::collections::BTreeMap<super::production::ProductType,usize>,pool:usize)->Option<Self>{
        Some(Self{observed_at,need,offers:super::l0::role_table::normalize(raw)?,held,pool})
    }
}

/// Legacy composition stock thresholds. They are demand hints only; the
/// current producer, actual quote, wallet and L2 commitments still decide
/// whether a purchase is possible.
pub fn control_specialist_due(fighters: usize, controllers: usize) -> bool {
    fighters >= 6 && controllers.saturating_mul(8) < fighters
}
pub fn airship_ratio_allows(ground_vehicles: usize, airships: usize) -> bool {
    ground_vehicles >= 6 && airships < (ground_vehicles / 8).clamp(1, 3)
}
pub fn signature_due(aircraft: bool, pool: usize, signatures: usize) -> bool {
    if aircraft { signatures.saturating_mul(2) <= pool }
    else { pool >= 4 && signatures.saturating_mul(5) < pool }
}
pub fn feedback_score(exposure: u32, gains: u32, experience: u32, damage: u32) -> Option<u64> {
    if exposure < 4 || gains < 2 || experience < 150 { return None; }
    Some(u64::from(experience.min(100_000)) * 1000
        / (u64::from(exposure) * 100 + u64::from(damage) * 2 + 200))
}

pub const CROSS_CONFIRM_TICKS: Tick = 360;
pub const CROSS_SAMPLE_TERM: Tick = 120;
pub const CROSS_SAVE_TICKS: Tick = 1800;
pub const CROSS_SAVE_REST: Tick = 600;
pub fn cross_idle_mass(total: usize, idle: usize) -> bool {
    (16..=512).contains(&total) && idle >= 12 && idle <= total
        && idle.saturating_mul(3) >= total.saturating_mul(2)
}

/// L1 cross-region funding advice. A bounded yield on new ground purchases
/// is not a second money reserve and must never cancel paid production.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CrossFunding {
    session: Option<u64>,
    target: Option<crate::core::ActorId>,
    last: Option<Tick>,
    since: Option<Tick>,
    sampled: Option<Tick>,
    until: Tick,
    after: Tick,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FundingAdvice { Normal, Confirming, YieldNewGround, Rest }
#[derive(Clone, Debug)]
pub struct CrossFundingFacts {
    pub observed_at: Tick,
    pub target: crate::core::ActorId,
    pub target_visible: Fact<bool>,
    pub cross_region_witness: Fact<bool>,
    pub peaceful_income: Fact<bool>,
    pub legal_shipyard_quote: Fact<bool>,
    pub building_line_free: Fact<bool>,
    pub no_naval_factory: Fact<bool>,
    pub ground_fighters: usize,
    pub idle_ground: usize,
}
impl CrossFunding {
    /// Repeated same-tick calls never extend a term. Any loss of current
    /// evidence interrupts yield immediately and retains the mandatory rest.
    pub fn advise(&mut self, now: Tick, f: &CrossFundingFacts) -> FundingAdvice {
        if self.session != Some(f.target.session) || self.last.is_some_and(|t| now < t) {
            *self = Self { session: Some(f.target.session), ..Self::default() };
        }
        self.last = Some(now);
        let valid = f.observed_at == now
            && [&f.target_visible, &f.cross_region_witness, &f.peaceful_income,
                &f.legal_shipyard_quote, &f.building_line_free, &f.no_naval_factory]
                .iter().all(|v| v.known() == Some(&true))
            && cross_idle_mass(f.ground_fighters, f.idle_ground);
        if self.target != Some(f.target) || !valid {
            self.target = Some(f.target);
            self.since = None;
            self.sampled = None;
            if now < self.until {
                self.until = 0;
                self.after = self.after.max(now.saturating_add(CROSS_SAVE_REST));
            }
        }
        if !valid { return FundingAdvice::Normal; }
        if self.sampled.is_some_and(|at| now.saturating_sub(at) > CROSS_SAMPLE_TERM) {
            self.since = None;
            if now < self.until {
                self.until = 0;
                self.after = self.after.max(now.saturating_add(CROSS_SAVE_REST));
            }
        }
        self.sampled = Some(now);
        let since = *self.since.get_or_insert(now);
        if now < self.until { return FundingAdvice::YieldNewGround; }
        if now < self.after { return FundingAdvice::Rest; }
        if now.saturating_sub(since) < CROSS_CONFIRM_TICKS { return FundingAdvice::Confirming; }
        if now == Tick::MAX { return FundingAdvice::Normal; }
        self.until = now.saturating_add(CROSS_SAVE_TICKS);
        self.after = self.until.saturating_add(CROSS_SAVE_REST);
        FundingAdvice::YieldNewGround
    }
}

// Active host-backed matchup projection. This deliberately models the
// direct-fire subset of legacy refresh_matchup, not hypothetical gunner or
// special-effect fire. A missing quality/coverage entry is Unknown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MatchupKind { Controller, Air, Battery, Standoff, Armour, Infantry }

#[derive(Clone, Debug)]
pub struct MatchupRow {
    pub kind: MatchupKind,
    pub ty: i64,
    pub near: usize,
    pub far: usize,
    pub covered: Option<usize>,
    /// Best proven direct weapon quality per buildable type (zero means
    /// modeled incompatible; missing means unresolved).
    pub quality: std::collections::BTreeMap<i64, u64>,
}

#[derive(Clone, Debug)]
pub struct MatchupFrame {
    pub observed_at: Tick,
    pub rows: Vec<MatchupRow>,
}

pub const MATCHUP_TERM: Tick = 120;

/// Legacy direct counter threshold and firing-range guards. A modeled
/// compatible slot is not a shot oracle or a claim of native damage parity.
pub fn matchup_quality(fire: super::l0::combat::DirectFire, kind: MatchupKind,
    enemy_reach: i32, control_immune: bool) -> u64 {
    let reach = fire.range_cells();
    let output = fire.output90();
    if output < 8 || reach <= 0 || fire.minimum_range_leptons >= fire.range_leptons
        || (kind == MatchupKind::Controller && !control_immune
            && reach <= enemy_reach.saturating_add(1))
        || (kind == MatchupKind::Battery && reach <= enemy_reach)
        || (kind == MatchupKind::Standoff && reach.saturating_add(2) < enemy_reach) {
        return 0;
    }
    output.saturating_add(reach.saturating_mul(4)) as u64
}

/// Weighted best quality per price for comparable, observed cohorts. Do not
/// use raw enemy population as if it were the native effectiveness ratio.
/// A cohort with no known offer on either strip cannot set the ratio.
pub fn matchup_mix(frame: &MatchupFrame,
    choices: &[super::runtime::reinforce::Candidate]) -> Option<(usize, usize)> {
    use super::runtime::reinforce::Product;
    let mut totals = [0u64; 2];
    let mut comparable = false;
    for row in frame.rows.iter().take(8) {
        let quality = |kind| choices.iter().filter(|c| c.kind == kind && c.cost > 0)
            .filter_map(|c| row.quality.get(&c.ty).map(|q|
                q.saturating_mul(1000) / c.cost as u64)).max();
        let (Some(i), Some(v)) = (quality(Product::Infantry), quality(Product::Armor)) else { continue; };
        let weight = (row.near.min(6)*2 + row.far.min(2)).max(1) as u64;
        totals[0] = totals[0].saturating_add(i.saturating_mul(weight));
        totals[1] = totals[1].saturating_add(v.saturating_mul(weight));
        comparable = true;
    }
    comparable.then(|| mix_band(totals[0], totals[1]))
}

/// Retain the native infantry ceiling's wallet-saving window without
/// starving the barracks when the base cannot afford any vehicle at all.
pub fn barracks_holds(foot: usize, armor: usize, refineries: usize, free: i64,
    vehicle_floor: i64, ceiling: usize) -> bool {
    if vehicle_floor <= 0 { return false; }
    let share=(foot as u128)*100;
    let limit=(foot.saturating_add(armor).max(1) as u128)*ceiling as u128;
    let full = share > limit;
    let rich = free >= vehicle_floor.saturating_mul(6);
    let fragile = refineries <= 1 && foot >= 5 && free < vehicle_floor.saturating_mul(3);
    let rich_needs_armor = rich && (foot >= 6 && full && armor.saturating_mul(2) < foot
        || foot >= 8 && share >= limit);
    fragile || rich_needs_armor || (full && !rich && free >= vehicle_floor.saturating_sub(500))
}

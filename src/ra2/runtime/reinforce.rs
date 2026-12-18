//! L1 production preferences. Only the visible shortfall can generate a purchase.
use super::{Asset, HostSnapshot, Line, Role};
use super::{Order, service::District};
use crate::core::{ActorId, Domain, Gateway};
use crate::ra2::l0::{plan_policy::BuildPlanItem as Item, strategy_policy::ARMY_TO_ATTACK};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Product {
    Miner,
    Infantry,
    Armor,
    /// Yard-maker: deliberately outside the fighter roster; shares Vehicle.
    Maker,
    Naval,
    Aircraft,
}
impl Product {
    pub fn factory(self) -> Item {
        match self {
            Self::Infantry => Item::Barracks,
            Self::Naval => Item::Shipyard,
            Self::Aircraft => Item::Aircraft,
            Self::Miner | Self::Armor | Self::Maker => Item::Weapons,
        }
    }
    pub(super) fn producer(self, f: &HostSnapshot) -> Option<Asset> {
        let mut facilities = f
            .assets
            .iter()
            .filter(|a| a.role == Role::Building(self.factory()));
        if f.autonomous {
            // A lease anchor for the shared category. The engine chooses the physical factory.
            facilities
                .find(|a| a.ready && f.auth.permits(a.id, Domain::Production))
                .copied()
        } else {
            let a = facilities.next()?;
            (facilities.next().is_none() && a.ready && f.auth.permits(a.id, Domain::Production))
                .then_some(*a)
        }
    }
    pub fn scope(self) -> crate::core::CommandScope {
        use crate::core::CommandScope::*;
        match self {
            Self::Infantry => Infantry,
            Self::Naval => Naval,
            Self::Aircraft => Aircraft,
            Self::Miner | Self::Armor | Self::Maker => Vehicle,
        }
    }
    pub fn native_take_index(self) -> i64 {
        match self {
            Self::Infantry => 2,
            Self::Miner | Self::Armor | Self::Maker => 3,
            Self::Naval => 4,
            Self::Aircraft => 5,
        }
    }
    pub fn line(self) -> &'static str {
        match self {
            Self::Infantry => "house.infantry",
            Self::Naval => "house.naval",
            Self::Aircraft => "house.aircraft",
            Self::Miner | Self::Armor | Self::Maker => "house.vehicle",
        }
    }
}
#[derive(Clone, Copy)]
pub struct Candidate {
    pub kind: Product,
    pub ty: i64,
    pub cost: i64,
    pub range: i64,
}
pub struct Roster {
    pub infantry: Line,
    pub reserve: Option<i64>,
    pub mobile: Vec<(ActorId, i64, Product)>,
    pub choices: Vec<Candidate>,
    /// Optional current, visibility-limited direct matchup survey.
    pub matchup: Option<crate::ra2::composition::MatchupFrame>,
    /// Current price-band counts of own ground fighters; None is unknown.
    pub held_tiers: Option<[[usize; 3]; 2]>,
    /// Observed Busy/Ready ground products with positively classified delivery kind.
    pub native_products: Vec<(i64, Product)>,
}
impl Roster {
    pub fn next(
        &self,
        f: &HostSnapshot,
        district: &District,
        gateway: &Gateway<Order>,
        committed: i64,
    ) -> Option<(Asset, Candidate)> {
        if f.autonomous {
            return self.plan(f,district,gateway,committed,(40,55),false,|_|true).map(|(a,c,_)|(a,c));
        }
        if district.vehicle != Line::Empty
                || self.infantry != Line::Empty
                || f.line != Line::Empty
        {
            return None;
        }
        let available = f
            .cash
            .saturating_sub(committed)
            .checked_sub(self.reserve?)?;
        let count = |kind| self.mobile.iter().filter(|x| x.2 == kind).count();
        let (foot, armor) = (count(Product::Infantry), count(Product::Armor));
        if foot + armor >= ARMY_TO_ATTACK {
            return None;
        }
        let priority = if armor <= foot {
            Product::Armor
        } else {
            Product::Infantry
        };
        self.choices
            .iter()
            .filter(|c| c.cost > 0 && c.cost <= available && matches!(c.kind, Product::Infantry | Product::Armor))
            .filter_map(|c| {
                if district.line(f, c.kind) != Line::Empty {
                    return None;
                }
                let a = c.kind.producer(f)?;
                let scope = Order::Train(c.ty, c.kind).scope(a.id)?;
                (!gateway.pending(scope)).then_some((a, *c))
            })
            .min_by_key(|(_, c)| {
                (
                    c.kind != priority,
                    self.mobile.iter().filter(|x| x.1 == c.ty).count(),
                    c.cost,
                    std::cmp::Reverse(c.range),
                    c.ty,
                )
            })
    }
}

impl Roster {
    /// Autonomous lane choice. The Copilot path retains its bounded explicit
    /// reinforcement policy. This function only ranks quotes; Service still
    /// owns the task, financial commitment and actual submission.
    pub(super) fn plan(&self, f: &HostSnapshot, d: &District, gateway: &Gateway<Order>,
        committed: i64, mix: (usize, usize), allow_counter: bool,
        lane_available: impl Fn(Product) -> bool) -> Option<(Asset, Candidate, bool)> {
        use crate::ra2::{composition::{armour_target, barracks_holds, dominant_due, matchup_need}, census::price_tier};
        let free = f.cash.saturating_sub(committed).checked_sub(self.reserve?)?;
        let count = |kind| self.mobile.iter().filter(|x| x.2 == kind).count();
        let fighters = count(Product::Infantry).saturating_add(count(Product::Armor));
        let foot_pending = match self.infantry {
            Line::Busy(ty) | Line::Ready(ty) => self.choices.iter().any(|c| c.ty == ty && c.kind == Product::Infantry)
                || self.native_products.contains(&(ty, Product::Infantry)),
            _ => false,
        };
        let foot = count(Product::Infantry).saturating_add(usize::from(foot_pending));
        // A native vehicle product is not necessarily a fighter (miner).
        let armor_pending = match d.vehicle {
            Line::Busy(ty) | Line::Ready(ty) => self.choices.iter().any(|c| c.ty == ty && c.kind == Product::Armor)
                || self.native_products.contains(&(ty, Product::Armor)),
            _ => false,
        };
        let armor = count(Product::Armor).saturating_add(usize::from(armor_pending));
        let miners = f.assets.iter().filter(|a| a.role == Role::Truck).count();
        let bays = f.assets.iter().filter(|a| a.role == Role::Building(Item::Refinery) && a.ready).count();
        let vehicle_floor = Product::Armor.producer(f).and_then(|_| self.choices.iter()
            .filter(|c| c.kind == Product::Armor && c.cost > 0).map(|c| c.cost).min());
        let hold_foot = vehicle_floor.is_some_and(|floor| barracks_holds(foot, armor, bays, free, floor, mix.1));
        let eligible = self.choices.iter().filter_map(|c| {
            if c.cost <= 0 || c.cost > free || !matches!(c.kind, Product::Armor | Product::Infantry)
                || !lane_available(c.kind) || d.line(f, c.kind) != Line::Empty
                || (c.kind == Product::Infantry && hold_foot) { return None; }
            let a = c.kind.producer(f)?;
            (!gateway.pending(c.kind.scope())).then_some((a, *c))
        }).collect::<Vec<_>>();
        // Below the core armour floor do not substitute more cheap infantry
        // for an affordable, legal chassis; another busy line doesn't block
        // the independent barracks.
        let core_due = armor < armour_target(miners);
        let core_has_offer = core_due && eligible.iter().any(|(_, c)| c.kind == Product::Armor);
        if allow_counter && !core_has_offer && fighters >= 4 {
            if let Some(frame) = self.matchup.as_ref().filter(|s| s.observed_at == f.now) {
                // Rows are ordered by local threat/class in the host. A row
                // whose live/pending coverage is unknown grants no counter.
                for row in frame.rows.iter().take(8) {
                    if row.covered.is_none_or(|n| n >= matchup_need(row.near, row.far, fighters)) { continue; }
                    let winner = eligible.iter().filter_map(|&(a, c)| {
                        let q = *row.quality.get(&c.ty)?;
                        if q == 0 { return None; }
                        // Preserve first refusal of a legal, idle vehicle line.
                        let spare = if c.kind == Product::Infantry && d.vehicle == Line::Empty {
                            free.saturating_sub(vehicle_floor.unwrap_or(0))
                        } else { free };
                        // The host does not expose true earned income. Keep
                        // the legacy finite-wallet remote preparation guard.
                        if c.cost > spare || row.near == 0 && c.cost > spare/3 { return None; }
                        Some((a, c, q))
                    }).max_by_key(|(_, c, q)| (q.saturating_mul(1000) / c.cost as u64,
                        *q, std::cmp::Reverse(c.cost), std::cmp::Reverse(c.ty)));
                    if let Some((a, c, _)) = winner { return Some((a, c, true)); }
                }
            }
        }
        let below_floor = (foot as u128)*100 < (foot.saturating_add(armor).max(1) as u128)*mix.0 as u128;
        let priority = if core_due || vehicle_floor.is_some_and(|floor| free < floor.saturating_mul(3)) {
            Product::Armor
        } else if below_floor { Product::Infantry } else { Product::Armor };
        // Legacy ordinary fallback: affordable price band, least occupied
        // band, least held type, dearest within the tie. An unknown price-band
        // census uses the older deterministic ranking rather than fake zeros.
        let ceiling = if free < 4000 { 1000 } else { i64::MAX };
        let held = |ty| self.mobile.iter().filter(|x| x.1 == ty).count();
        eligible.into_iter().filter(|(_, c)| c.cost <= ceiling || core_has_offer && c.kind == Product::Armor)
            .min_by_key(|(_, c)| {
                let pool = count(c.kind);
                let band = price_tier(c.cost.min(i32::MAX as i64) as i32);
                let occupancy = self.held_tiers.map(|v| v[usize::from(c.kind == Product::Armor)][band]);
                (c.kind != priority, dominant_due(pool, held(c.ty)), occupancy.unwrap_or_default(),
                    if occupancy.is_some() { band } else { 0 }, held(c.ty),
                    if occupancy.is_some() { -c.cost } else { c.cost },
                    std::cmp::Reverse(c.range), c.ty)
            }).map(|(a,c)| (a,c,false))
    }
}

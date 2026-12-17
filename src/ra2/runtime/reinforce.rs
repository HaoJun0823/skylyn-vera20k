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
}
impl Product {
    pub fn factory(self) -> Item {
        match self {
            Self::Infantry => Item::Barracks,
            _ => Item::Weapons,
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
    pub fn line(self) -> &'static str {
        match self {
            Self::Infantry => "house.infantry",
            _ => "house.vehicle",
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
}
impl Roster {
    pub fn next(
        &self,
        f: &HostSnapshot,
        district: &District,
        gateway: &Gateway<Order>,
        committed: i64,
    ) -> Option<(Asset, Candidate)> {
        if !f.autonomous
            && (district.vehicle != Line::Empty
                || self.infantry != Line::Empty
                || f.line != Line::Empty)
        {
            return None;
        }
        let available = f
            .cash
            .saturating_sub(committed)
            .checked_sub(self.reserve?)?;
        let count = |kind| self.mobile.iter().filter(|x| x.2 == kind).count();
        let (foot, armor) = (count(Product::Infantry), count(Product::Armor));
        if foot + armor
            >= if f.autonomous {
                3 * ARMY_TO_ATTACK
            } else {
                ARMY_TO_ATTACK
            }
        {
            return None;
        }
        let priority = if armor <= foot {
            Product::Armor
        } else {
            Product::Infantry
        };
        self.choices
            .iter()
            .filter(|c| c.cost > 0 && c.cost <= available && c.kind != Product::Miner)
            .filter_map(|c| {
                if district.line(c.kind) != Line::Empty {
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

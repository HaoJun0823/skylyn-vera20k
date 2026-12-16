//! Adapted from `src/rules/combat_capability.rs` at cd3087b954.
//! The original arithmetic, alternative-weapon aggregation, and distinction
//! between direct and unmodeled effects are retained. RuleSet/WeaponType
//! references are replaced by verified input values. Not a native hit oracle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeaponEffect {
    Disabled,
    Direct,
    Repair,
    MindControl,
    Temporal,
    Locomotor,
    Parasite,
    Bomb,
    Indirect,
    Area,
    Sacrifice,
    Unknown,
}

/// Thousandths of estimated HP per volley and per 90 simulation frames.
/// Keep small positive Verses distinct from zero. Wide bounded integers make
/// comparisons deterministic; no claim about actual hit chance or damage cap.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DirectFire {
    pub volley_milli: u64,
    pub output90_milli: u64,
    pub range_leptons: i32,
    pub minimum_range_leptons: i32,
}

impl DirectFire {
    pub fn output90(self) -> i32 {
        (self.output90_milli / 1000).min(i32::MAX as u64) as i32
    }
    pub fn range_cells(self) -> i32 {
        self.range_leptons.max(0).saturating_add(255) / 256
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeaponMatch {
    Direct(DirectFire),
    Incompatible,
    Unmodeled(WeaponEffect),
}

/// These are interpreted rule facts, not raw INI guesses. None = unavailable
/// or unmodeled. The adapter must not replace missing evidence with zero.
#[derive(Debug, Clone, Copy)]
pub struct WeaponFacts {
    pub effect: WeaponEffect,
    pub aa: Option<bool>,
    pub ag: Option<bool>,
    pub damage: Option<i32>,
    pub burst: Option<i32>,
    pub rof: Option<i32>,
    pub range_leptons: Option<i32>,
    pub minimum_range_leptons: Option<i32>,
    pub armor_multiplier: Option<f64>,
    pub armor_allows_fire: Option<bool>,
}
#[derive(Debug, Clone, Copy)]
pub struct TargetFacts {
    pub airborne: Option<bool>,
    pub immune: Option<bool>,
}

/// Value depends on the actual target's armor interaction and live mode.
/// Host/terrain/ownership legality is still checked elsewhere.
pub fn weapon_match(w: &WeaponFacts, target: TargetFacts) -> WeaponMatch {
    use WeaponEffect::*;
    if matches!(w.effect, Disabled | Repair) {
        return WeaponMatch::Incompatible;
    }
    let Some(airborne) = target.airborne else {
        return WeaponMatch::Unmodeled(Unknown);
    };
    match if airborne { w.aa } else { w.ag } {
        Some(false) => return WeaponMatch::Incompatible,
        None => return WeaponMatch::Unmodeled(Unknown),
        Some(true) => {}
    }
    if w.effect != Direct {
        return WeaponMatch::Unmodeled(w.effect);
    }
    match target.immune {
        Some(true) => return WeaponMatch::Incompatible,
        None => return WeaponMatch::Unmodeled(Unknown),
        Some(false) => {}
    }
    let (
        Some(damage),
        Some(burst),
        Some(rof),
        Some(range),
        Some(minimum),
        Some(multiplier),
        Some(can_fire),
    ) = (
        w.damage,
        w.burst,
        w.rof,
        w.range_leptons,
        w.minimum_range_leptons,
        w.armor_multiplier,
        w.armor_allows_fire,
    )
    else {
        return WeaponMatch::Unmodeled(Unknown);
    };
    if !multiplier.is_finite() {
        return WeaponMatch::Unmodeled(Unknown);
    }
    if !can_fire || multiplier <= 0.0 {
        return WeaponMatch::Incompatible;
    }
    if damage <= 0 || range <= 0 || minimum < 0 || minimum >= range {
        return WeaponMatch::Unmodeled(Unknown);
    }
    WeaponMatch::Direct(estimate_direct(
        damage, burst, rof, range, minimum, multiplier,
    ))
}

// Caller has validated finite positive damage/Verses and a useful firing ring.
fn estimate_direct(
    damage: i32,
    burst: i32,
    rof: i32,
    range: i32,
    minimum: i32,
    multiplier: f64,
) -> DirectFire {
    let volley = (f64::from(damage) * multiplier * f64::from(burst.max(1)) * 1000.0)
        .clamp(1.0, 1_000_000_000_000.0) as u64;
    let rate = volley.saturating_mul(90) / rof.max(1) as u64;
    DirectFire {
        volley_milli: volley,
        output90_milli: rate.max(1),
        range_leptons: range,
        minimum_range_leptons: minimum,
    }
}

/// An alternative weapon is not simultaneous fire. Keep separate maximum
/// volley and sustained output estimates; do not sum the chassis's slots.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FireEstimate {
    pub volley_milli: u64,
    pub output90_milli: u64,
    pub range_cells: i32,
    pub direct_reach_cells: i32,
    pub special_reach_cells: i32,
    pub uncertain: bool,
}

impl FireEstimate {
    pub fn add(&mut self, answer: WeaponMatch) {
        match answer {
            WeaponMatch::Direct(fire) => {
                self.volley_milli = self.volley_milli.max(fire.volley_milli);
                self.direct_reach_cells = self.direct_reach_cells.max(fire.range_cells());
                // The longest-range slot need not be the best damage slot.
                // Keep the range of the sustained-output choice with it.
                if (fire.output90_milli, fire.range_cells())
                    > (self.output90_milli, self.range_cells)
                {
                    self.output90_milli = fire.output90_milli;
                    self.range_cells = fire.range_cells();
                }
            }
            WeaponMatch::Unmodeled(_) => self.uncertain = true,
            WeaponMatch::Incompatible => {}
        }
    }

    /// A compatible but unmodeled effect remains a potential threat, not
    /// an ordinary firing solution. Keep the native authored range separate.
    pub fn add_weapon(&mut self, answer: WeaponMatch, range_leptons: i32) {
        if matches!(answer, WeaponMatch::Unmodeled(_)) {
            let reach = range_leptons.max(0).saturating_add(255) / 256;
            self.special_reach_cells = self.special_reach_cells.max(reach);
        }
        self.add(answer);
    }

    pub fn shots_to_finish(self, hp: i32) -> u32 {
        if self.volley_milli == 0 || hp <= 0 || self.uncertain {
            return u32::MAX;
        }
        (u64::try_from(hp).unwrap_or(0) * 1000)
            .div_ceil(self.volley_milli)
            .min(u32::MAX as u64) as u32
    }

    /// Conservative time-to-kill estimate in simulation frames.
    pub fn finish_ticks(self, hp: i32) -> Option<u64> {
        if self.uncertain || self.output90_milli == 0 || hp <= 0 {
            return None;
        }
        Some((hp as u64 * 90_000).div_ceil(self.output90_milli))
    }
}

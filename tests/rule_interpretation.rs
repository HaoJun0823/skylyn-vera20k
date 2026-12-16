use skylyn::ra2::l0::{combat::*, legacy_timing::*};
fn weapon() -> WeaponFacts {
    WeaponFacts {
        effect: WeaponEffect::Direct,
        aa: Some(false),
        ag: Some(true),
        damage: Some(40),
        burst: Some(2),
        rof: Some(30),
        range_leptons: Some(1280),
        minimum_range_leptons: Some(0),
        armor_multiplier: Some(0.5),
        armor_allows_fire: Some(true),
    }
}
#[test]
fn legacy_direct_fire_arithmetic_matches_input() {
    let t = TargetFacts {
        airborne: Some(false),
        immune: Some(false),
    };
    let WeaponMatch::Direct(f) = weapon_match(&weapon(), t) else {
        panic!("expected direct")
    };
    assert_eq!(f.volley_milli, 40_000);
    assert_eq!(f.output90_milli, 120_000);
    assert_eq!(f.range_cells(), 5);
}
#[test]
fn target_mode_and_armor_are_not_fixed_unit_tags() {
    let w = weapon();
    assert_eq!(
        weapon_match(
            &w,
            TargetFacts {
                airborne: Some(true),
                immune: Some(false)
            }
        ),
        WeaponMatch::Incompatible
    );
    let mut w2 = w;
    w2.armor_multiplier = None;
    assert_eq!(
        weapon_match(
            &w2,
            TargetFacts {
                airborne: Some(false),
                immune: Some(false)
            }
        ),
        WeaponMatch::Unmodeled(WeaponEffect::Unknown)
    );
    let mut w3 = w;
    w3.effect = WeaponEffect::MindControl;
    assert_eq!(
        weapon_match(
            &w3,
            TargetFacts {
                airborne: Some(false),
                immune: Some(false)
            }
        ),
        WeaponMatch::Unmodeled(WeaponEffect::MindControl)
    );
}
#[test]
fn alternative_weapons_are_not_simultaneous_fire() {
    let t = TargetFacts {
        airborne: Some(false),
        immune: Some(false),
    };
    let mut w2 = weapon();
    w2.damage = Some(20);
    w2.range_leptons = Some(2560);
    let mut result = FireEstimate::default();
    result.add(weapon_match(&weapon(), t));
    result.add(weapon_match(&w2, t));
    assert_eq!(result.output90_milli, 120_000);
    assert_eq!(result.range_cells, 5);
    assert_eq!(result.direct_reach_cells, 10);
    result.add_weapon(WeaponMatch::Unmodeled(WeaponEffect::MindControl), 2560);
    assert_eq!(result.special_reach_cells, 10);
    assert_eq!(result.finish_ticks(100), None);
}
#[test]
fn old_crate_trip_formula_is_preserved() {
    assert_eq!(crate_trip_frames((0, 0), (0, 0)), 600);
    assert_eq!(crate_trip_frames((5, 9), (15, 4)), 720);
    assert_eq!(crate_trip_frames((0, 0), (300, 300)), CRATE_MAX_TRIP_FRAMES);
}

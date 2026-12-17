use skylyn::{core::*,ra2::*};
use skylyn::ra2::composition::*;
#[test]
fn legacy_composition_bounds(){
    assert_eq!(armour_target(9),5);
    assert_eq!(mix_band(0,0),(40,55));
    assert_eq!(mix_band(100,0),(45,60));
    assert_eq!(mix_band(0,100),(25,40));
    assert_eq!(matchup_need(0,100,10),2);
    assert_eq!(air_stock_target(100),6);
    assert!(dominant_due(5,3));
    assert!(!dominant_due(3,3));
}
#[test]
fn mixed_policy_preserves_total_and_requires_current_facts(){
    let mut w=World{tick:1,..World::default()};
    w.composition=Some(CompositionFrame{observed_at:1,enemy_infantry:Fact::Known(10),enemy_vehicles:Fact::Known(10),miners:Fact::Known(9)});
    let p=mixed_policy(&w,4,false).unwrap();
    assert_eq!(p.infantry_target+p.ground_combat_target,4);
    w.tick=2;assert!(mixed_policy(&w,4,false).is_none());
}

#[test]
fn pending_credit_answers_only_one_combat_gap(){
    let need=[3,3,2,0,0,9,9];
    let weights=[800,800,500,0,0,1000,1000];
    assert_eq!(best_gap(&need,&weights),Some((0,2400)));
    assert_eq!(pending_role_discount(need,&weights),Some([2,3,2,0,0,9,9]));
    assert_eq!(best_gap(&need,&[249,0,0,0,0,1000,1000]),None);
}

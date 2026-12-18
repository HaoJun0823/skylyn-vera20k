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

#[test]
fn direct_matchup_preserves_controller_battery_and_standoff_range_guards() {
    use skylyn::ra2::l0::combat::DirectFire;
    let fire=DirectFire{output90_milli:100_000,range_leptons:1536,minimum_range_leptons:0,..Default::default()};
    assert_eq!(matchup_quality(fire,MatchupKind::Controller,5,false),0);
    assert_eq!(matchup_quality(fire,MatchupKind::Controller,5,true),124);
    assert_eq!(matchup_quality(fire,MatchupKind::Battery,6,false),0);
    assert_eq!(matchup_quality(fire,MatchupKind::Standoff,9,false),0);
    assert_eq!(matchup_quality(fire,MatchupKind::Air,10,false),124);
    assert_eq!(matchup_quality(DirectFire{output90_milli:7000,..fire},MatchupKind::Armour,2,false),0);
}

#[test]
fn active_mix_uses_quality_per_cost_and_requires_comparable_offers() {
    use skylyn::ra2::runtime::reinforce::{Candidate,Product};
    let choices=[Candidate{kind:Product::Infantry,ty:1,cost:200,range:512},
        Candidate{kind:Product::Armor,ty:2,cost:900,range:1024}];
    let mut sample=MatchupFrame{observed_at:10,rows:vec![MatchupRow{kind:MatchupKind::Armour,ty:44,
        near:3,far:1,covered:Some(0),quality:[(1,400),(2,900)].into_iter().collect()}]};
    assert_eq!(matchup_mix(&sample,&choices),Some((38,53)));
    sample.rows[0].quality.remove(&2);
    assert_eq!(matchup_mix(&sample,&choices),None);
}

#[test]
fn infantry_ceiling_does_not_consume_the_tank_saving_window_or_stop_all_opening_foot() {
    assert!(barracks_holds(7,3,2,700,900,55));
    assert!(!barracks_holds(7,3,2,200,900,55));
    assert!(!barracks_holds(0,0,1,600,900,55));
    assert!(barracks_holds(5,1,1,2000,900,55));
    assert!(!barracks_holds(7,3,2,700,0,55));
}

# Continuation 86 — Legacy test cross-reference

Inventory of every explicit `#[test]` function in the remaining three original Assist test modules.
Each row describes a related current source or fixture, not a copied/executed original simulation test.
**C** = related active contract fixture(s), not necessarily the same full assertion; **L** = L0 source semantics only (may include inline unit tests); **G** = material native behavior gap.
All original native scenario tests remain archived; current candidate Rust tests have not been executed in this environment. The external guest still does not implement native building, specialist, or power execution.

## assist/build/tests.rs (38)

| Original test | Mapping | Related path or remaining gap |
|---|---|---|
| `ap020_r5a_generator_placement_is_not_a_second_purchase` | C | `tests/production_contract.rs`, `tests/placement_contract.rs` |
| `ap020_r5b_grid_wait_is_bounded_and_receipt_scoped` | L | `src/ra2/l0/technology.rs`, `src/ra2/l0/construction_policy.rs` |
| `ap020_r5b_first_core_can_use_commissioning_window` | L | `src/ra2/l0/construction_policy.rs`, `src/ra2/l0/technology.rs` |
| `ap020_r5e_live_tech_preserves_defaults_and_native_authority` | L | `src/ra2/l0/technology.rs`, `src/ra2/l0/build_candidates.rs` |
| `ap020_r5e_refinery_exception_requires_explicit_exclusion_and_no_product` | L | `src/ra2/l0/technology.rs` |
| `ap020_r5e_capped_yard_maker_does_not_request_a_support_building` | C | `tests/census_funding_84_contract.rs` |
| `ap020_r5f_excluded_bay_ignores_unrelated_paid_product` | L | `src/ra2/l0/technology.rs`, `src/ra2/l0/build_policy.rs` |
| `ap020_r5f_recovery_wallet_requires_known_unfundability` | L | `src/ra2/l0/finance.rs`, `src/ra2/l0/technology.rs` |
| `ap020_r5f_site_pages_do_not_mark_partial_search_exhausted` | L | `src/ra2/l0/placement.rs`, `src/ra2/l0/terrain_policy.rs` |
| `ap020_r5f_native_role_preference_only_falls_back_on_failure` | L | `src/ra2/l0/build_candidates.rs`, `src/ra2/l0/plan_policy.rs` |
| `ap020_r5f_alternate_income_and_single_line_require_rule_evidence` | L | `src/ra2/l0/technology.rs`, `src/ra2/l0/build_policy.rs` |
| `ap020_r5b_declared_cap_never_unlocks_research` | L | `src/ra2/l0/technology.rs` |
| `ap020_r5b_research_appointment_does_not_renew_same_type` | L | `src/ra2/l0/technology.rs` |
| `site_job_waits_for_place_feedback_before_advancing` | C | `tests/placement_contract.rs`, `tests/production_contract.rs` |
| `l2_refusal_keeps_the_same_building_site` | C | `tests/production_contract.rs`, `tests/placement_contract.rs` |
| `site_job_clearing_has_a_bound_and_preserves_the_ready_product` | C | `tests/placement_contract.rs`, `tests/production_contract.rs` |
| `production_only_site_clearing_never_scatter_orders_units` | C | `tests/placement_contract.rs`, `tests/ownership.rs` |
| `a_finished_structure_without_any_site_waits_instead_of_cancelling` | C | `tests/production_contract.rs`, `tests/placement_contract.rs` |
| `a_stalled_autoplay_wall_releases_its_native_strip_after_the_site_timeout` | L | `src/ra2/l0/walls.rs`, `src/ra2/l0/placement.rs` |
| `the_industrial_plant_is_chosen_by_its_factory_flag` | L | `src/ra2/l0/special_buildings.rs` |
| `the_advanced_structures_are_chosen_by_their_own_keys` | L | `src/ra2/l0/special_buildings.rs`, `src/ra2/l0/plan_policy.rs` |
| `a_towers_armament_comes_from_its_own_weapons` | L | `src/ra2/l0/defense.rs`, `src/ra2/l0/roles.rs` |
| `the_opening_is_power_then_barracks_then_income_then_tech` | L | `src/ra2/l0/plan_policy.rs`, `src/ra2/l0/construction_policy.rs` |
| `a_ground_tower_is_preferred_to_a_dearer_anti_air_one` | L | `src/ra2/l0/defense.rs` |
| `a_structure_waiting_for_a_cell_is_not_bought_again` | C | `tests/production_contract.rs` |
| `ap020_r2_blocked_refinery_yields_to_legal_barracks` | L | `src/ra2/l0/technology.rs`, `src/ra2/l0/construction_policy.rs` |
| `ap020_r2_captured_radar_provider_counts_even_without_named_preference` | L | `src/ra2/l0/build_candidates.rs`, `src/ra2/l0/technology.rs` |
| `ap020_r5b_restricted_optional_tree_yields_to_native_core` | L | `src/ra2/l0/technology.rs`, `src/ra2/l0/construction_policy.rs` |
| `a_base_without_a_refinery_rebuilds_income_before_defenses` | C | `tests/economic_contract.rs`, `tests/census_funding_84_contract.rs` |
| `zero_harvesters_without_a_war_factory_rebuilds_the_miner_line` | C | `tests/economic_contract.rs`, `tests/census_funding_84_contract.rs` |
| `the_tech_buildings_are_not_what_the_harvester_reserve_holds_money_for` | L | `src/ra2/l0/build_policy.rs`, `src/ra2/l0/finance.rs` |
| `the_aircraft_plant_is_the_rules_aircraft_factory` | L | `src/ra2/l0/plan_policy.rs`, `src/ra2/l0/role_table.rs` |
| `the_third_refinery_is_off_the_table` | C | `tests/economic_contract.rs`, `tests/census_funding_84_contract.rs` |
| `the_second_war_factory_waits_for_a_surplus` | C | `tests/investment_contract.rs` |
| `a_plant_that_is_building_is_the_plant_the_base_was_short_of` | C | `tests/production_contract.rs`, `tests/census_funding_84_contract.rs` |
| `a_plant_that_was_destroyed_is_the_plant_the_base_buys_again` | C | `tests/economic_contract.rs`, `tests/census_funding_84_contract.rs` |
| `a_house_does_not_own_the_other_side_s_units` | C | `tests/ownership.rs`, `tests/census_funding_84_contract.rs` |
| `a_superweapon_plot_grants_a_strike_and_a_power_plant_does_not` | L | `src/ra2/l0/strategic_buildings.rs` |

## assist/composition/tests.rs (24)

| Original test | Mapping | Related path or remaining gap |
|---|---|---|
| `ap020_r5e_recovery_holds_stock_but_releases_proven_restriction` | L | `src/ra2/l0/technology.rs`, `src/ra2/l0/strategy_policy.rs` |
| `same_frame_unit_proposals_share_the_native_line_without_double_charging` | C | `tests/production_contract.rs` |
| `the_last_miner_is_queued_before_any_new_soldier` | C | `tests/economic_contract.rs` |
| `a_buildable_replacement_mcv_gets_the_last_three_thousand_credits` | C | `tests/census_funding_84_contract.rs` |
| `the_last_miner_saves_money_instead_of_spending_on_infantry` | C | `tests/economic_contract.rs` |
| `a_barracks_below_the_infantry_share_makes_soldiers` | C | `tests/composition_contract.rs` |
| `a_house_with_no_factory_queues_nothing` | C | `tests/production_contract.rs` |
| `a_rich_house_with_an_idle_war_factory_starts_a_vehicle` | C | `tests/economic_contract.rs` |
| `the_vehicle_line_does_not_buy_one_type_forever` | L | `src/ra2/l0/role_table.rs`, `src/ra2/l0/roles.rs` |
| `an_aircraft_line_makes_an_aircraft_once_the_hangar_stands` | L | `src/ra2/l0/plan_policy.rs`, `src/ra2/l0/roles.rs` |
| `an_army_past_its_infantry_share_buys_the_vehicle_instead` | C | `tests/composition_contract.rs` |
| `a_barracks_holds_while_the_wallet_is_below_the_war_factory` | L | `src/ra2/l0/finance.rs`, `src/ra2/l0/construction_policy.rs` |
| `a_barracks_opens_with_the_dog` | G | native specialist recruitment priority not connected |
| `a_house_with_its_engineers_and_dogs_still_builds_a_spy` | G | native spy purchase sequence not connected |
| `a_wallet_holding_one_tank_starts_the_war_factory` | C | `tests/economic_contract.rs` |
| `the_infantry_ceiling_does_not_wait_for_a_tank_the_wallet_can_never_reach` | C | `tests/composition_contract.rs` |
| `unlocked_advanced_units_receive_a_bounded_share` | C | `tests/composition_contract.rs` |
| `spy_and_engineer_are_distinct_purchases_not_alternative_capture_clicks` | G | distinct native specialist purchase/dispatch not connected |
| `spy_purchase_cooldown_is_not_engineer_failure_debt` | G | independent spy purchase failure ledger not connected |
| `the_engineer_ledger_stops_a_line_whose_errands_are_not_landing` | G | native engineer failure admission ledger not connected |
| `u19_proposed_engineer_is_not_a_failed_purchase` | G | native engineer purchase-to-job callback not connected |
| `engineers_still_walking_to_capturable_buildings_are_not_failed_purchases` | G | engineer purchase-to-job failure ledger not connected |
| `rich_mixed_armies_stop_mass_rifleman_recruitment` | C | `tests/composition_contract.rs` |
| `a_rich_wallet_holds_excess_infantry_until_armour_catches_up` | C | `tests/composition_contract.rs` |

## assist/orders/tests.rs (49)

| Original test | Mapping | Related path or remaining gap |
|---|---|---|
| `a_transport_is_not_counted_as_army` | C | `tests/rule_interpretation.rs`, `tests/census_funding_84_contract.rs` |
| `an_engineer_drops_the_walk_when_the_ground_turns_bad` | C | `tests/capture_contract.rs`, `tests/joint_81_contract.rs` |
| `an_empty_carrier_asks_a_rifleman_aboard` | C | `tests/transport_contract.rs` |
| `a_second_order_in_the_same_frame_is_refused` | C | `tests/ownership.rs`, `tests/lifecycle_86_contract.rs` |
| `ground_object_cells_names_what_stands_on_the_map` | L | `src/ra2/l0/placement.rs`, `src/ra2/l0/site_risk.rs` |
| `a_paradrop_lands_on_the_army_not_in_the_enemy_base` | G | paradrop native landing execution not connected |
| `a_soldier_deploys_when_the_fight_reaches_it` | G | infantry native deploy toggle not connected |
| `a_building_this_house_owns_is_not_a_target` | C | `tests/capture_contract.rs`, `tests/combat_contract.rs` |
| `a_spy_targets_the_building_worth_the_most` | G | native spy target scoring/dispatch not connected |
| `a_rifleman_garrisons_with_the_capture_click` | G | native building garrison admission not connected |
| `a_hurt_vehicle_is_sent_into_the_depot` | G | native repair bay entry not connected |
| `a_hurt_unit_without_depot_remains_held_even_in_a_won_fight` | L | `src/ra2/l0/advance_policy.rs`, `src/ra2/l0/orders_policy.rs` |
| `a_capture_order_walks_the_rifleman_into_the_building` | G | native infantry garrison capture-click not connected |
| `an_off_map_cell_is_not_an_order` | C | `tests/native_orders_85_contract.rs` |
| `riflemen_garrison_a_bunker_of_their_own` | G | native owned bunker garrison not connected |
| `a_garrison_is_capped_so_the_army_keeps_its_riflemen` | L | `src/ra2/l0/orders_policy.rs` |
| `riflemen_already_inside_count_against_the_garrison_cap` | G | native bunker passenger count not connected |
| `a_charged_super_is_fired_at_the_enemy_yard` | C | `tests/ability_contract.rs`, `tests/super_85_contract.rs` |
| `a_power_held_for_our_own_force_is_not_fired_at_the_enemy` | C | `tests/super_85_contract.rs` |
| `the_wrench_is_clicked_once_per_wound` | L | `src/ra2/l0/orders_policy.rs` |
| `a_hero_pulls_out_well_before_the_ordinary_line` | L | `src/ra2/l0/advance_policy.rs` |
| `a_building_that_does_not_sell_is_written_off` | G | native sell / irrecoverable status not connected |
| `an_engineer_takes_the_enemy_tech_before_the_maps_own_money` | C | `tests/capture_contract.rs`, `tests/ordinary_80_contract.rs` |
| `an_engineer_takes_the_derrick_while_the_house_has_no_income` | C | `tests/capture_contract.rs`, `tests/ordinary_80_contract.rs` |
| `a_structure_answers_for_every_cell_of_its_foundation` | C | `tests/super_85_contract.rs`, `tests/placement_contract.rs` |
| `an_engineer_captures_the_neutral_building_nobody_owns` | C | `tests/capture_contract.rs`, `tests/ordinary_80_contract.rs` |
| `an_engineer_takes_the_unguarded_derrick_over_the_guarded_lab` | C | `tests/capture_contract.rs`, `tests/joint_81_contract.rs` |
| `an_engineer_does_not_walk_through_the_enemy_base` | C | `tests/capture_contract.rs`, `tests/joint_81_contract.rs` |
| `an_engineer_does_not_walk_through_a_guard_to_reach_its_target` | C | `tests/capture_contract.rs`, `tests/joint_81_contract.rs` |
| `a_captured_yard_packs_and_the_last_one_does_not` | C | `tests/recovery_contract.rs`, `tests/capture_recovery_contract.rs` |
| `a_dog_is_not_sent_at_what_its_jaw_cannot_take` | C | `tests/combat_contract.rs`, `tests/native_orders_85_contract.rs` |
| `an_engineer_is_not_sent_at_a_building_it_cannot_take` | C | `tests/capture_contract.rs` |
| `a_dug_in_soldier_keeps_its_pose_until_the_fight_is_gone` | G | native deployed infantry pose admission not connected |
| `an_idle_scout_walks_to_a_crate_near_it` | G | native crate scouting not connected |
| `a_crate_out_of_reach_is_not_a_job_for_a_scout` | L | `src/ra2/l0/legacy_timing.rs`, `src/ra2/l0/navigation.rs` |
| `a_seen_distant_crate_can_get_a_single_scout_assignment` | G | native crate scouting not connected |
| `a_crate_across_the_map_is_not_a_job_for_a_fighter_either` | L | `src/ra2/l0/legacy_timing.rs`, `src/ra2/l0/readiness_policy.rs` |
| `an_area_guard_unit_is_not_a_unit_with_a_job` | C | `tests/ownership.rs`, `tests/actor_autonomy.rs` |
| `a_cell_across_the_water_is_not_an_order` | C | `tests/native_orders_85_contract.rs`, `tests/actor_autonomy.rs` |
| `a_hurt_unit_walks_to_the_nearest_repair_bay` | L | `src/ra2/l0/advance_policy.rs`, `tests/census_funding_84_contract.rs` |
| `remote_captured_structures_are_held_without_an_actual_attack` | C | `tests/ordinary_80_contract.rs`, `tests/joint_81_contract.rs` |
| `autonomous_power_targets_respect_their_actual_kind` | C | `tests/super_85_contract.rs`, `tests/chrono_86_contract.rs` |
| `temporary_super_capacity_is_waiting_not_a_failed_plan` | C | `tests/ability_contract.rs`, `tests/chrono_86_contract.rs`, `tests/lifecycle_86_contract.rs` |
| `queued_source_and_warp_clicks_receive_separate_timestamps` | C | `tests/chrono_86_contract.rs` |
| `rejected_super_launch_has_short_retry_instead_of_long_silence` | G | legacy short retry differs; ambiguous launch intentionally quarantined |
| `a_captured_yard_stays_open_until_it_truly_needs_evacuation` | C | `tests/recovery_contract.rs`, `tests/joint_81_contract.rs` |
| `support_powers_respect_their_individual_lobby_switch` | G | native per-power lobby switches not connected |
| `a_free_support_power_is_not_blocked_by_an_income_reserve` | G | native free support power funding exception not connected |
| `u11_observed_asset_ownership_is_the_receipt_not_the_engineer` | C | `tests/capture_contract.rs`, `tests/capture_recovery_contract.rs` |

## Accounting

Total: 111; C = 54, L = 35, G = 22.
No original scenario is claimed to have executed or matched end-to-end.

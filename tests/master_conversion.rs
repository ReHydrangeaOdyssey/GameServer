use game_logic::model::Rarity;
use game_server::{master_conversion, protocol::game::model as wire, rarity::RarityOverrides};
use std::collections::BTreeMap;

#[test]
fn uf_only_master_preserves_the_absent_main_slot() {
    let value = wire::CharacterMasterData {
        id: 1,
        skill_ids: vec![7],
        skill1_id: Some(0),
        skill2_id: Some(7),
        ..Default::default()
    };
    let rarity = RarityOverrides(BTreeMap::from([(1, Rarity::default())]));
    let converted = master_conversion::character(value, &rarity).unwrap();
    assert_eq!(converted.skill1_id, 0);
    assert_eq!(converted.skill2_id, 7);
    assert_eq!(converted.skill_ids, vec![7]);
}

#[test]
fn tactics_cost_above_game_limit_is_rejected_before_core_construction() {
    assert!(
        master_conversion::tactics(wire::TacticsMasterData {
            tp_cost: 101,
            ..Default::default()
        })
        .is_err()
    );
}

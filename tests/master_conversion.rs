use game_logic::model::Rarity;
use game_server::{master_conversion, protocol::game::model as wire, rarity::RarityOverrides};
use std::collections::BTreeMap;

#[test]
fn processed_skill_rejects_missing_or_zero_required_levels() {
    let skill = |level| wire::SkillMasterData {
        id: 1,
        max_activation_count: u32::MAX,
        main_effect: Some(wire::SkillEffectComponentData {
            code: "ENEMY_ONE_ATTACK".into(),
            level,
            effect_id: Some(wire::SkillEffectId::SkillEffectAttack as i32),
            target_range: Some(wire::SkillTargetRange::Single as i32),
            target_side: Some(wire::SkillTargetSide::Enemy as i32),
            correction_value: Some(1.25),
            ..Default::default()
        }),
        ..Default::default()
    };
    for level in [None, Some(0), Some(8)] {
        assert!(master_conversion::skill(skill(level)).is_err());
    }
    for level in [1, 7] {
        let converted = master_conversion::skill(skill(Some(level))).unwrap();
        assert_eq!(converted.main_effect.level, Some(level));
        assert_eq!(converted.probability_level, None);
    }
}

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
    let valid = wire::TacticsMasterData {
        tp_cost: 100,
        ..Default::default()
    };
    assert_eq!(
        master_conversion::tactics(valid.clone()).unwrap().tp_cost,
        100
    );
    assert_eq!(
        master_conversion::tactics(wire::TacticsMasterData {
            tp_cost: 101,
            ..valid
        }),
        Err(game_logic::Error::InvalidValue("Tactics TP cost"))
    );
}

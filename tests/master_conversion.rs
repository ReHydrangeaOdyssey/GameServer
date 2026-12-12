use game_logic::model::Rarity;
use game_server::{master_conversion, protocol::game::model as wire, rarity::RarityOverrides};
use std::collections::BTreeMap;

#[test]
fn processed_status_skill_requires_the_csv_derived_fields() {
    use game_logic::model::{
        SkillEffectID, SkillTargetRange, SkillTargetSide, StatusAbnormalityID,
    };
    use wire::skill_effect_component_data::EffectData;

    let skill = |target_range, rate| wire::SkillMasterData {
        id: 1,
        probability_level: Some(2),
        max_activation_count: u32::MAX,
        main_effect: Some(wire::SkillEffectComponentData {
            code: "ENEMY_STATUS_SLEEP".into(),
            effect_id: Some(SkillEffectID::StatusAbnormality as i32),
            target_range: Some(target_range as i32),
            target_side: Some(SkillTargetSide::Enemy as i32),
            effect_data: Some(EffectData::StatusAbnormality(
                wire::SkillStatusAbnormalityData {
                    status_abnormality_id: StatusAbnormalityID::Coma as i32,
                    application_rate: rate,
                },
            )),
            ..Default::default()
        }),
        ..Default::default()
    };
    assert!(master_conversion::skill(skill(SkillTargetRange::All, 0.40)).is_ok());
    assert!(master_conversion::skill(skill(SkillTargetRange::Single, 0.40)).is_err());
    assert!(master_conversion::skill(skill(SkillTargetRange::All, 0.60)).is_err());
}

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
    for level in [None, Some(0), Some(9)] {
        assert!(master_conversion::skill(skill(level)).is_err());
    }
    for level in [1, 7, 8] {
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
fn arena_accepts_zero_main_skill_for_a_character_with_no_skill_candidates() {
    use game_logic::{master_data::MasterData, model::ProcessedMasterData};
    use game_server::{arena::Arena, protocol::game::publicapi::ArenaPartyCharacter};

    let value = wire::CharacterMasterData {
        id: 1356,
        hp: 100,
        skill1_id: Some(0),
        skill2_id: Some(0),
        ..Default::default()
    };
    let rarity = RarityOverrides(BTreeMap::from([(1356, Rarity::default())]));
    assert!(
        master_conversion::character(
            wire::CharacterMasterData {
                skill1_id: None,
                ..value.clone()
            },
            &rarity,
        )
        .is_err()
    );
    let body = master_conversion::character(value, &rarity).unwrap();
    let arena = Arena {
        master: MasterData::new(ProcessedMasterData {
            characters: vec![body],
            ..Default::default()
        })
        .unwrap(),
        formations: BTreeMap::from([(1, vec![])]),
    };
    let mut entry = ArenaPartyCharacter {
        character_id: 1356,
        position: 1,
        main_skill_id: 0,
        follower_character_id: vec![0; 2],
        ability_id: vec![0; 2],
    };
    let party = arena
        .prepare(1, 1, std::slice::from_ref(&entry), 0)
        .unwrap();
    assert_eq!(party[0].character.skill_state.skill_id, 0);
    assert!(party[0].character.uf_skill_state.is_none());
    entry.main_skill_id = 99;
    assert!(arena.prepare(1, 1, &[entry], 0).is_err());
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

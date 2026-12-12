use super::{enumeration, required};
use crate::protocol::game::model as wire;
use game_logic::{Error, model as core};

pub fn tactics(value: wire::TacticsMasterData) -> Result<core::TacticsMasterData, Error> {
    if value.tp_cost > 100 {
        return Err(Error::InvalidValue("Tactics TP cost"));
    }
    Ok(core::TacticsMasterData {
        id: value.id,
        name: value.name,
        description: value.description,
        category: enumeration(value.category)?,
        tp_cost: u8::try_from(value.tp_cost).map_err(|_| Error::InvalidValue("TP"))?,
        stage_effects: value
            .stage_effects
            .into_iter()
            .map(stage)
            .collect::<Result<_, _>>()?,
        end_type: enumeration(value.end_type)?,
        duration_seconds: value.duration_seconds,
        effect_count: value.effect_count,
        count_consume_trigger: enumeration(value.count_consume_trigger)?,
        effects: value
            .effects
            .into_iter()
            .map(tactics_effect)
            .collect::<Result<_, _>>()?,
        use_condition: enumeration(value.use_condition)?,
    })
}
fn stage(value: wire::TacticsStageEffectData) -> Result<core::TacticsStageEffectData, Error> {
    use core::TacticsStageEffectDataIncreaseData as C;
    use wire::tactics_stage_effect_data::IncreaseData as W;
    let data = match required(value.increase_data)? {
        W::IncreaseValue(v) => C::IncreaseValue(v),
        W::IncreaseUintValue(v) => C::IncreaseUintValue(v),
        W::BattleSpecialIncrease(v) => C::BattleSpecialIncrease(parameters(v)),
    };
    Ok(core::TacticsStageEffectData {
        effect_id: enumeration(value.effect_id)?,
        target: enumeration(value.target)?,
        effect_index: value.effect_index,
        increase_data: Some(data),
    })
}
fn tactics_effect(value: wire::TacticsEffectData) -> Result<core::TacticsEffectData, Error> {
    use core::TacticsEffectDataEffectData as C;
    use wire::tactics_effect_data::EffectData as W;
    let data = match required(value.effect_data)? {
        W::CorrectionValue(v) => C::CorrectionValue(v),
        W::UintValue(v) => C::UintValue(v),
        W::HpRecovery(v) => C::HpRecovery(core::TacticsHpRecoveryData {
            recovery_type: enumeration(v.recovery_type)?,
            recovery_rate: v.recovery_rate,
        }),
        W::BattleSpecial(v) => C::BattleSpecial(core::TacticsBattleSpecialData {
            special_type: enumeration(v.special_type)?,
            parameters: parameters(required(v.parameters)?),
            trigger: enumeration(v.trigger)?,
        }),
    };
    Ok(core::TacticsEffectData {
        effect_id: enumeration(value.effect_id)?,
        target: enumeration(value.target)?,
        effect_data: Some(data),
    })
}
fn parameters(v: wire::TacticsBattleSpecialParameters) -> core::TacticsBattleSpecialParameters {
    core::TacticsBattleSpecialParameters {
        attack: v.attack,
        defense: v.defense,
        speed: v.speed,
        skill_activation_rate: v.skill_activation_rate,
        max_tp: v.max_tp,
        battle_score: v.battle_score,
        guild_battle_score: v.guild_battle_score,
        castle_break_score: v.castle_break_score,
        assault_castle_break_rate: v.assault_castle_break_rate,
        assault_castle_break_score: v.assault_castle_break_score,
        hate: v.hate,
        castle_level: v.castle_level,
        bp_recovery: v.bp_recovery,
        tp_recovery: v.tp_recovery,
        attack_count_score: v.attack_count_score,
        castle_break_score_limit: v.castle_break_score_limit,
        hp_recovery_value: v.hp_recovery_value,
        revive_rate: v.revive_rate,
        attack_target_rate: v.attack_target_rate,
    }
}

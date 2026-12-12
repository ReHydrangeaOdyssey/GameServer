use super::{enumeration, required};
use crate::protocol::game::model as wire;
use game_logic::{Error, model as core};

use game_logic::composite_skill::{CompositeSkill, SkillEffectComponent};

pub fn skill(value: wire::SkillMasterData) -> Result<CompositeSkill, Error> {
    let main_input = required(value.main_effect)?;
    let fixed = main_input.effect_id == Some(core::SkillEffectID::Attack as i32)
        && main_input.damage_value_type == Some(core::SkillDamageValueType::Fixed as i32);
    let fixed_ability = fixed.then(|| {
        main_input.code != "FLAT_ENEMY_ONE_ATTACK"
            || !value
                .sub_effects
                .iter()
                .any(|sub| sub.code == "SELF_DAMAGE")
    });
    let reaction_rate = matches!(
        main_input.code.as_str(),
        "SELF_COUNTER" | "SELF_TAUNT" | "FOLLOW_UP_FRIEND_ATTACK"
    )
    .then_some(1000);
    if value.activation_rate != 0.0
        || main_input.reaction_rate_permille != reaction_rate
        || value
            .sub_effects
            .iter()
            .any(|sub| sub.reaction_rate_permille.is_some())
    {
        return Err(Error::InvalidValue("Skill activation or reaction rate"));
    }
    if main_input.fixed_damage_ability_enabled != fixed_ability
        || value
            .sub_effects
            .iter()
            .any(|sub| sub.fixed_damage_ability_enabled.is_some())
    {
        return Err(Error::InvalidValue(
            "missing or misplaced fixed Skill Ability flag",
        ));
    }
    let main = component(value.id, main_input, value.activation_rate)?;
    if main.effect.max_activation_count != value.max_activation_count {
        return Err(Error::InvalidValue("skill activation count"));
    }
    let sub = value
        .sub_effects
        .into_iter()
        .map(|v| component(value.id, v, value.activation_rate))
        .collect::<Result<_, _>>()?;
    let skill = CompositeSkill {
        main_effect: main,
        sub_effects: sub,
        probability_level: value.probability_level,
    };
    skill.validate()?;
    for component in std::iter::once(&skill.main_effect).chain(&skill.sub_effects) {
        validate_status_component(component, skill.probability_level)?;
    }
    Ok(skill)
}

fn validate_status_component(
    component: &SkillEffectComponent,
    level: Option<u32>,
) -> Result<(), Error> {
    use core::StatusAbnormalityID as Status;
    let expected = match component.code.as_str() {
        "ENEMY_STATUS_BLIND" => Status::Blindness,
        "ENEMY_STATUS_DISABLE_AOE" => Status::RangeAttackDisabled,
        "ENEMY_STATUS_POISON" => Status::Poison,
        "ENEMY_STATUS_SILENCE" => Status::Silence,
        "ENEMY_STATUS_SLEEP" => Status::Coma,
        _ => return Ok(()),
    };
    const RATES: [f32; 5] = [0.20, 0.40, 0.60, 0.80, 0.99];
    let rate = level
        .and_then(|level| level.checked_sub(1))
        .and_then(|index| RATES.get(index as usize).copied());
    let effect = &component.effect;
    if effect.target_side == core::SkillTargetSide::Enemy
        && effect.target_range == core::SkillTargetRange::All
        && matches!(&effect.effect_data,
            Some(core::SkillMasterDataEffectData::StatusAbnormality(data))
                if data.status_abnormality_id == expected && Some(data.application_rate) == rate)
    {
        Ok(())
    } else {
        Err(Error::InvalidValue(
            "Skill status target or derived application rate",
        ))
    }
}

fn component(
    id: u32,
    value: wire::SkillEffectComponentData,
    activation_rate: f32,
) -> Result<SkillEffectComponent, Error> {
    use core::SkillMasterDataEffectData as C;
    use wire::skill_effect_component_data::EffectData as W;
    let special = matches!(
        value.code.as_str(),
        "SELF_BUFF_NORMAL_ATTACK_DAMAGE"
            | "SELF_BUFF_MAX_HP"
            | "SELF_IMMUNE_ENEMY_STATUS_SKILL"
            | "SELF_NULLIFY_RECEIVED_DAMAGE"
            | "IGNORE_ENEMY_DEF"
            | "ENEMY_RANDOM_STATUS_INFLICT"
            | "ENEMY_STATUS_INFLICT"
            | "SELF_COUNTER"
            | "SELF_TAUNT"
            | "FOLLOW_UP_FRIEND_ATTACK"
            | "SELF_DAMAGE"
            | "DAMAGE_X2"
            | "ENEMY_POISON_DAMAGE"
    );
    let effect_id: core::SkillEffectID = if special {
        if value.effect_id.is_some() {
            return Err(Error::InvalidValue(
                "special Skill must use its string code",
            ));
        }
        core::SkillEffectID::Special
    } else {
        enumeration(required(value.effect_id)?)?
    };
    // Special codes must have an explicit executor; never reinterpret one as a basic damage effect.
    if value.code.contains("_CHEST_BONUS") {
        return Err(Error::InvalidValue("unsupported skill modifier"));
    }
    let condition = value.target_condition.unwrap_or_default();
    let mut range = None;
    let data = match value.effect_data {
        Some(W::RandomAttack(v)) => {
            range = Some((v.min_hit_count, v.max_hit_count));
            Some(C::RandomAttack(core::SkillRandomAttackData {
                hit_count: v.min_hit_count,
            }))
        }
        Some(W::StatusAbnormality(v)) => {
            Some(C::StatusAbnormality(core::SkillStatusAbnormalityData {
                status_abnormality_id: enumeration(v.status_abnormality_id)?,
                application_rate: v.application_rate,
            }))
        }
        Some(W::StatCorrection(v)) => Some(C::StatCorrection(core::SkillStatCorrectionData {
            stat_target: enumeration(v.stat_target)?,
        })),
        Some(W::Heal(v)) => Some(C::Heal(core::SkillHealData {
            can_heal_incapacitated: v.can_heal_incapacitated,
            heal_rate: v.heal_rate,
        })),
        None => None,
    };
    let effect = core::SkillMasterData {
        id,
        name: String::new(),
        description: String::new(),
        effect_id,
        activation_rate,
        correction_value: value.correction_value.unwrap_or(0.0),
        target_range: if special && value.target_range.is_none() {
            core::SkillTargetRange::Single
        } else {
            enumeration(required(value.target_range)?)?
        },
        target_condition: core::SkillTargetConditionData {
            condition_id: enumeration(condition.condition_id)?,
            status_abnormality_id: enumeration(condition.status_abnormality_id)?,
        },
        max_activation_count: if value.code == "SELF_BUFF_NORMAL_ATTACK_DAMAGE"
            || matches!(
                effect_id,
                core::SkillEffectID::Buff | core::SkillEffectID::Debuff
            ) {
            1
        } else {
            u32::MAX
        },
        damage_value_type: enumeration(value.damage_value_type.unwrap_or(0))?,
        target_side: if special && value.target_side.is_none() {
            core::SkillTargetSide::SelfTarget
        } else {
            enumeration(required(value.target_side)?)?
        },
        effect_data: data,
    };
    if matches!(
        effect_id,
        core::SkillEffectID::Attack | core::SkillEffectID::Buff | core::SkillEffectID::Debuff
    ) && value.correction_value.is_none()
        || matches!(
            value.code.as_str(),
            "SELF_BUFF_NORMAL_ATTACK_DAMAGE" | "SELF_BUFF_MAX_HP"
        ) && value.correction_value.is_none()
    {
        return Err(Error::InvalidValue("missing skill correction"));
    }
    Ok(SkillEffectComponent {
        code: value.code,
        level: value.level,
        effect,
        random_hit_range: range,
    })
}

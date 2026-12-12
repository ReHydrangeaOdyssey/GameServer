use super::{enumeration, required};
use crate::protocol::game::model as wire;
use game_logic::{Error, model as core};

#[allow(deprecated)] // The wire variant remains decodable solely to reject the obsolete table.
pub fn ability(value: wire::AbilityMasterData) -> Result<core::AbilityMasterData, Error> {
    use core::AbilityMasterDataEffectData as C;
    use wire::ability_master_data::EffectData as W;
    let condition = required(value.activation_condition)?;
    let data = match required(value.effect_data)? {
        W::Correction(v) => C::Correction(core::AbilityCorrectionData {
            correction_value: v.correction_value,
        }),
        W::NoParameter(_) => C::NoParameter(core::AbilityNoParameterData {}),
        W::StatusAbnormality(v) => C::StatusAbnormality(core::AbilityStatusAbnormalityData {
            status: v.status.map(enumeration).transpose()?,
            avoidance_type: v.avoidance_type.map(enumeration).transpose()?,
        }),
        W::StatCorrection(v) => C::StatCorrection(core::AbilityStatCorrectionData {
            attack: v.attack,
            defense: v.defense,
        }),
        W::IncapacitatedAllyCountStatCorrection(_) => {
            return Err(Error::InvalidValue("obsolete ally KO count table"));
        }
    };
    Ok(core::AbilityMasterData {
        id: value.id,
        name: value.name,
        description: value.description,
        allowed_attributes: value
            .allowed_attributes
            .into_iter()
            .map(enumeration)
            .collect::<Result<_, _>>()?,
        activation_rate: value.activation_rate,
        max_activation_count: value.max_activation_count,
        activation_condition: core::AbilityActivationConditionData {
            condition_id: enumeration(condition.condition_id)?,
            condition_value: condition.condition_value,
            turn_timing: enumeration(condition.turn_timing)?,
        },
        effect_id: enumeration(value.effect_id)?,
        target: enumeration(value.target)?,
        effect_data: Some(data),
    })
}

mod ability;
mod skill;
mod tactics;
pub use ability::ability;
pub use skill::skill;
pub use tactics::tactics;

use crate::protocol::game::model as wire;
use game_logic::{Error, model as core};
pub fn enumeration<T: TryFrom<u32, Error = Error>>(value: i32) -> Result<T, Error> {
    T::try_from(u32::try_from(value).map_err(|_| Error::InvalidValue("negative enum"))?)
}
fn required<T>(value: Option<T>) -> Result<T, Error> {
    value.ok_or(Error::InvalidValue("missing master field"))
}
pub fn character(
    value: wire::CharacterMasterData,
    rarity: &dyn crate::rarity::RaritySource,
) -> Result<core::CharacterMasterData, Error> {
    let skill1 = required(value.skill1_id)?;
    let skill2 = required(value.skill2_id)?;
    let expected: Vec<_> = [skill1, skill2].into_iter().filter(|id| *id != 0).collect();
    if value.skill_ids != expected {
        return Err(Error::InvalidValue("skill slots/reference mismatch"));
    }
    // The executor uses the first entry as the main Skill; never promote a lone UF.
    if skill1 == 0 && skill2 != 0 {
        return Err(Error::InvalidValue("standalone UF activation unavailable"));
    }
    Ok(core::CharacterMasterData {
        id: value.id,
        title: String::new(),
        name: String::new(),
        rarity: rarity.rarity(value.id)?,
        attribute: enumeration(value.attribute)?,
        hp: value.hp,
        attack: u16::try_from(value.attack).map_err(|_| Error::InvalidValue("attack"))?,
        defense: u16::try_from(value.defense).map_err(|_| Error::InvalidValue("defense"))?,
        speed: enumeration(value.speed)?,
        bp: u16::try_from(value.bp).map_err(|_| Error::InvalidValue("BP"))?,
        skill_ids: value.skill_ids,
        ability_ids: value.ability_ids,
        tactics_ids: value.tactics_ids,
    })
}

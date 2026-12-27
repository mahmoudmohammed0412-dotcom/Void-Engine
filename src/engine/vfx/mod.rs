//! Effects made of several parts, such as an explosion with a flash, fire and smoke.

mod effect_part;
mod effect_player;
mod effect_preset;
mod live;

pub use effect_part::EffectPart;
pub(crate) use effect_part::{EffectLook, PartEvent};
pub use effect_player::EffectPlayer;
pub use effect_preset::EffectPreset;
#[doc(hidden)]
pub use live::Live;

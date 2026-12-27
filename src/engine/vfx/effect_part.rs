use serde::{Deserialize, Serialize};

use super::Live;
use crate::component::Component;

/// When an object is there in the effect of an `EffectPlayer`, which is on the same object or
/// above it. Before and after that its lamp, mesh and sprite can not be seen, and its
/// ParticleSystem throws nothing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EffectPart {
    /// Seconds after the start of the effect.
    pub start: f32,
    /// In seconds. Particles that still fly live to their end.
    pub length: f32,
    /// How many seconds a lamp or a sprite needs to get its full strength.
    pub fade_in: f32,
    /// How many seconds before its end it gets weaker.
    pub fade_out: f32,
    /// How large a mesh or a sprite is at the start, 1 is its normal size.
    pub start_scale: f32,
    pub end_scale: f32,

    /// It is public, so `..Default::default()` works in scripts.
    #[serde(skip)]
    #[doc(hidden)]
    pub live: Live<PartState>,
}

impl Component for EffectPart {}

impl Default for EffectPart {
    fn default() -> Self {
        Self {
            start: 0.0,
            length: 1.0,
            fade_in: 0.0,
            fade_out: 0.0,
            start_scale: 1.0,
            end_scale: 1.0,
            live: Live::default(),
        }
    }
}

/// How the object is drawn right now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct EffectLook {
    pub shown: bool,
    /// From 0 to 1.
    pub strength: f32,
    pub scale: f32,
}

impl Default for EffectLook {
    fn default() -> Self {
        Self { shown: true, strength: 1.0, scale: 1.0 }
    }
}

impl EffectLook {
    pub const HIDDEN: Self = Self { shown: false, strength: 0.0, scale: 1.0 };
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Before,
    Now,
    After,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PartEvent {
    Start,
    End,
}

#[derive(Default)]
pub struct PartState {
    /// The round of the effect that `phase` belongs to.
    round: u32,
    phase: Phase,
    /// It belongs to an effect that decides when it starts.
    pub(crate) led: bool,
    pub(crate) look: EffectLook,
}

impl PartState {
    pub(crate) fn is_now(&self) -> bool {
        self.phase == Phase::Now
    }
}

impl EffectPart {
    pub fn end(&self) -> f32 {
        self.start.max(0.0) + self.length.max(0.0)
    }

    /// `clock` is the time and the number of the round. None while the effect does not run.
    /// Every part is there for at least one frame, also when it is very short.
    pub(crate) fn step(&mut self, clock: Option<(f32, u32)>) -> Option<PartEvent> {
        let Some((time, round)) = clock else {
            let was_now = self.live.is_now();
            self.live.phase = Phase::Before;
            return was_now.then_some(PartEvent::End);
        };
        if self.live.round != round {
            (self.live.round, self.live.phase) = (round, Phase::Before);
        }
        match self.live.phase {
            Phase::Before if time >= self.start => {
                self.live.phase = Phase::Now;
                Some(PartEvent::Start)
            }
            Phase::Now if time >= self.end() => {
                self.live.phase = Phase::After;
                Some(PartEvent::End)
            }
            _ => None,
        }
    }

    pub(crate) fn look_at(&self, time: f32) -> EffectLook {
        if !self.live.is_now() {
            return EffectLook::HIDDEN;
        }
        let length = self.length.max(0.0);
        let age = (time - self.start.max(0.0)).clamp(0.0, length);
        let fade = |seconds: f32, all: f32| if all > 0.0 { (seconds / all).min(1.0) } else { 1.0 };
        let part = if length > 0.0 { age / length } else { 0.0 };
        EffectLook {
            shown: true,
            strength: fade(age, self.fade_in).min(fade(length - age, self.fade_out)),
            scale: self.start_scale + (self.end_scale - self.start_scale) * part,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_starts_fades_and_ends() {
        let mut part = EffectPart {
            start: 1.0,
            length: 2.0,
            fade_in: 0.5,
            fade_out: 1.0,
            start_scale: 0.0,
            end_scale: 4.0,
            ..Default::default()
        };
        assert_eq!(part.step(Some((0.5, 1))), None);
        assert_eq!(part.look_at(0.5), EffectLook::HIDDEN);
        assert_eq!(part.step(Some((1.25, 1))), Some(PartEvent::Start));
        assert_eq!(part.look_at(1.25), EffectLook { shown: true, strength: 0.5, scale: 0.5 });
        assert_eq!(part.look_at(2.0), EffectLook { shown: true, strength: 1.0, scale: 2.0 });
        assert_eq!(part.look_at(2.75), EffectLook { shown: true, strength: 0.25, scale: 3.5 });
        assert_eq!(part.step(Some((3.0, 1))), Some(PartEvent::End));
        // again in the next round, and also when a frame is longer than the part
        assert_eq!(part.step(Some((9.0, 2))), Some(PartEvent::Start));
        assert_eq!(part.step(None), Some(PartEvent::End));
        assert_eq!(part.step(None), None);
    }
}

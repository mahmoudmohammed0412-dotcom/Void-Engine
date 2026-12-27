use std::sync::atomic::{AtomicU32, Ordering};

use serde::{Deserialize, Serialize};

use super::Live;
use crate::component::{Component, Parent, Transform};
use crate::ecs::{EngineObject, Scene};

/// After a long pause, such as loading, the effect does not jump. The same as for particles.
const MAX_STEP: f32 = 0.1;
const SHORTEST_ROUND: f32 = 0.01;

/// Plays all objects below it that have an `EffectPart`, each at its own time.
/// It lasts until the last part ends.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EffectPlayer {
    pub play_on_start: bool,
    pub looping: bool,
    /// How many seconds a loop waits before it starts again.
    pub loop_delay: f32,
    /// Destroys the object after the last part and the last particle.
    pub destroy_on_end: bool,

    /// It is public, so `..Default::default()` works in scripts.
    #[serde(skip)]
    #[doc(hidden)]
    pub live: Live<PlayerState>,
}

impl Component for EffectPlayer {}

impl Default for EffectPlayer {
    fn default() -> Self {
        Self {
            play_on_start: true,
            looping: false,
            loop_delay: 0.0,
            destroy_on_end: false,
            live: Live::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    New,
    Playing,
    /// By a script or a button.
    Stopped,
    /// All parts had their time.
    Ended,
}

#[derive(Default)]
pub struct PlayerState {
    mode: Mode,
    time: f32,
    round: u32,
}

/// Another number for every round of every effect, so a part always notices a new one.
fn next_round() -> u32 {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

impl EffectPlayer {
    /// Starts from the beginning, also while it plays.
    pub fn play(&mut self) {
        *self.live = PlayerState { mode: Mode::Playing, time: 0.0, round: next_round() };
    }

    /// Ends all parts. The particles that fly live to their end.
    pub fn stop(&mut self) {
        self.live.mode = Mode::Stopped;
    }

    pub fn is_playing(&self) -> bool {
        self.live.mode == Mode::Playing || self.live.mode == Mode::New && self.play_on_start
    }

    /// Seconds since it started.
    pub fn time(&self) -> f32 {
        self.live.time
    }

    pub(crate) fn is_stopped(&self) -> bool {
        self.live.mode == Mode::Stopped
    }

    /// Nothing more starts.
    pub(crate) fn has_ended(&self) -> bool {
        matches!(self.live.mode, Mode::Stopped | Mode::Ended)
    }

    /// For `EffectPart::step`.
    pub(crate) fn clock(&self) -> Option<(f32, u32)> {
        let runs = matches!(self.live.mode, Mode::Playing | Mode::Ended);
        runs.then_some((self.live.time, self.live.round))
    }

    /// `length` is where its last part ends. `is_over` is when nothing of it can be seen any
    /// more, and `repeat` then starts it again, to look at it in the editor.
    pub(crate) fn advance(&mut self, length: f32, delta: f32, is_over: bool, repeat: bool) {
        let starts = self.live.mode == Mode::New && (self.play_on_start || repeat);
        if starts || repeat && is_over && self.live.mode == Mode::Ended {
            // the first frame shows the beginning
            self.play();
            return;
        }
        if self.live.mode != Mode::Playing {
            return;
        }
        self.live.time += delta.clamp(0.0, MAX_STEP);
        if !self.looping {
            if self.live.time >= length {
                self.live.mode = Mode::Ended;
            }
            return;
        }
        let round = (length + self.loop_delay.max(0.0)).max(SHORTEST_ROUND);
        if self.live.time >= round {
            self.live.time %= round;
            self.live.round = next_round();
        }
    }

    /// The effect that decides when this object is there: on the object or above it.
    pub fn of(scene: &Scene, object: EngineObject) -> Option<EngineObject> {
        let mut current = object;
        while scene.get_component::<Self>(current).is_none() {
            let Some(Parent::Object(parent)) = scene.get_component::<Transform>(current)?.parent()
            else {
                return None;
            };
            current = parent;
        }
        Some(current)
    }

    /// The object of the player and everything below it, without the other effects in it.
    pub fn objects(scene: &Scene, player: EngineObject) -> Vec<EngineObject> {
        let mut found = vec![player];
        let mut next = 0;
        while next < found.len() {
            let children = scene.children(found[next]);
            let mine = |child: &EngineObject| scene.get_component::<Self>(*child).is_none();
            let at = next + 1;
            found.splice(at..at, children.into_iter().filter(mine));
            next += 1;
        }
        found
    }
}

use std::time::Instant;

/// More would make the steps of the physics too large.
const MAX_SCALE: f32 = 10.0;

/// Updated once per frame by the main loop.
pub struct Time {
    /// How fast the game runs: 0 stops it for a pause, 0.5 is slow motion. Particles,
    /// physics and effects follow it. The user interface does not.
    pub scale: f32,
    last: Instant,
    delta: f32,
    real_delta: f32,
    total: f64,
}

impl Default for Time {
    fn default() -> Self {
        Self { scale: 1.0, last: Instant::now(), delta: 0.0, real_delta: 0.0, total: 0.0 }
    }
}

impl Time {
    pub fn update(&mut self) {
        let now = Instant::now();
        self.advance((now - self.last).as_secs_f32());
        self.last = now;
    }

    pub fn advance(&mut self, delta: f32) {
        let scale = if self.scale.is_finite() { self.scale.clamp(0.0, MAX_SCALE) } else { 1.0 };
        self.real_delta = delta;
        self.delta = delta * scale;
        self.total += self.delta as f64;
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Seconds since the previous frame. 0 while the game is paused, see `scale`.
    pub fn delta(&self) -> f32 {
        self.delta
    }

    /// Like `delta`, but it also goes on in a pause.
    pub fn real_delta(&self) -> f32 {
        self.real_delta
    }

    /// Seconds since the loop started, without the pauses.
    pub fn total(&self) -> f32 {
        self.total as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pause_stops_only_the_game() {
        let mut time = Time::default();
        time.advance(0.5);
        assert_eq!((time.delta(), time.real_delta(), time.total()), (0.5, 0.5, 0.5));
        time.scale = 0.0;
        time.advance(0.5);
        assert_eq!((time.delta(), time.real_delta(), time.total()), (0.0, 0.5, 0.5));
        time.scale = 0.5;
        time.advance(0.5);
        assert_eq!((time.delta(), time.total()), (0.25, 0.75));
        time.scale = f32::NAN;
        time.advance(0.25);
        assert_eq!(time.delta(), 0.25);
    }
}

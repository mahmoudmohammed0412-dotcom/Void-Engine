use std::time::Instant;

/// Updated once per frame by the main loop.
pub struct Time {
    last: Instant,
    delta: f32,
    total: f64,
}

impl Default for Time {
    fn default() -> Self {
        Self { last: Instant::now(), delta: 0.0, total: 0.0 }
    }
}

impl Time {
    pub fn update(&mut self) {
        let now = Instant::now();
        self.advance((now - self.last).as_secs_f32());
        self.last = now;
    }

    pub fn advance(&mut self, delta: f32) {
        self.delta = delta;
        self.total += delta as f64;
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Seconds since the previous frame.
    pub fn delta(&self) -> f32 {
        self.delta
    }

    /// Seconds since the loop started.
    pub fn total(&self) -> f32 {
        self.total as f32
    }
}

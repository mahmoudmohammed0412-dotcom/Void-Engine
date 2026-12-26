use std::f32::consts::TAU;
use std::sync::atomic::{AtomicU32, Ordering};

use glam::{Mat4, Vec3};

use super::{EmitShape, ParticleSystem};

/// After a long pause, such as loading, the particles do not jump.
const MAX_STEP: f32 = 0.1;
const SHORTEST_ROUND: f32 = 0.01;
const SHORTEST_LIFE: f32 = 0.001;

/// Fast random numbers. They only have to look random.
#[derive(Default)]
struct Random(u32);

impl Random {
    /// Two systems must not look the same.
    fn wake(&mut self) {
        static NEXT: AtomicU32 = AtomicU32::new(1);
        if self.0 == 0 {
            self.0 = NEXT.fetch_add(1, Ordering::Relaxed).wrapping_mul(0x9E37_79B9) | 1;
        }
    }

    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// From 0 to 1.
    fn part(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1 << 24) as f32
    }

    /// From -1 to 1.
    fn side(&mut self) -> f32 {
        self.part() * 2.0 - 1.0
    }

    /// `random` is how much the value can differ, from 0 to 1.
    fn around(&mut self, value: f32, random: f32) -> f32 {
        value * (1.0 + self.side() * random.clamp(0.0, 1.0))
    }

    fn direction(&mut self) -> Vec3 {
        let y = self.side();
        let (sin, cos) = (self.part() * TAU).sin_cos();
        let radius = (1.0 - y * y).max(0.0).sqrt();
        Vec3::new(cos * radius, y, sin * radius)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Particle {
    /// In the world, or in the space of the object when the system is local.
    pub position: Vec3,
    pub velocity: Vec3,
    pub age: f32,
    pub lifetime: f32,
    pub size: f32,
    /// In radians.
    pub angle: f32,
    spin: f32,
    /// Any number, for the frame of the picture.
    pub frame: u32,
}

impl Particle {
    /// From 0 to 1.
    pub fn life(&self) -> f32 {
        self.age / self.lifetime
    }

    /// False when it is dead.
    fn advance(&mut self, fall: Vec3, slower: f32, delta: f32) -> bool {
        self.age += delta;
        self.velocity = (self.velocity + fall * delta) * slower;
        self.position += self.velocity * delta;
        self.angle += self.spin * delta;
        self.age < self.lifetime && self.position.is_finite()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    New,
    Playing,
    /// By a script or a button.
    Stopped,
    /// It was not a loop.
    Over,
}

/// The particles that fly right now. They are not saved: a copy starts from the beginning, and
/// two systems with the same settings are equal.
#[derive(Default)]
pub struct LiveParticles {
    pub(crate) particles: Vec<Particle>,
    random: Random,
    mode: Mode,
    /// In this round.
    time: f32,
    /// The burst of this round is still missing.
    bursts: bool,
    /// The part of a particle that did not fit in the last frame.
    owed: f32,
    asked: u32,
    /// The world matrix of the last frame.
    last_place: Option<Mat4>,
    /// Around all particles, in their space.
    pub(crate) bounds: Option<[Vec3; 2]>,
}

impl Clone for LiveParticles {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl PartialEq for LiveParticles {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::fmt::Debug for LiveParticles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} particles", self.particles.len())
    }
}

/// Where a particle starts and where it flies to, in the space of the object.
fn start(settings: &ParticleSystem, random: &mut Random) -> (Vec3, Vec3) {
    let radius = settings.radius.max(0.0);
    let half = settings.angle.clamp(0.0, 360.0).to_radians() / 2.0;
    let (place, direction) = match settings.shape {
        EmitShape::Cone if settings.flat => {
            let (sin, cos) = (random.side() * half).sin_cos();
            (Vec3::X * random.side() * radius, Vec3::new(sin, cos, 0.0))
        }
        EmitShape::Cone => {
            // the root spreads them evenly over a disk
            let (z, x) = (random.part() * TAU).sin_cos();
            let place = Vec3::new(x, 0.0, z) * radius * random.part().sqrt();
            let (z, x) = (random.part() * TAU).sin_cos();
            let (sin, cos) = (half * random.part().sqrt()).sin_cos();
            (place, Vec3::new(x * sin, cos, z * sin))
        }
        EmitShape::Sphere if !settings.flat => {
            let direction = random.direction();
            (direction * radius * random.part().cbrt(), direction)
        }
        EmitShape::Sphere | EmitShape::Circle => {
            let (y, x) = (random.part() * TAU).sin_cos();
            let direction = Vec3::new(x, y, 0.0);
            (direction * radius * random.part().sqrt(), direction)
        }
        EmitShape::Box => {
            let side = Vec3::new(random.side(), random.side(), random.side());
            (side * settings.box_size / 2.0, Vec3::Y)
        }
    };
    if settings.flat { (place.with_z(0.0), direction) } else { (place, direction) }
}

impl LiveParticles {
    pub fn play(&mut self) {
        (self.mode, self.time, self.bursts, self.owed) = (Mode::Playing, 0.0, true, 0.0);
    }

    pub fn stop(&mut self) {
        self.mode = Mode::Stopped;
    }

    pub fn clear(&mut self) {
        self.particles.clear();
        self.asked = 0;
    }

    pub fn emit(&mut self, count: u32) {
        self.asked = self.asked.saturating_add(count);
    }

    pub fn is_playing(&self, play_on_start: bool) -> bool {
        self.mode == Mode::Playing || self.mode == Mode::New && play_on_start
    }

    pub fn count(&self) -> usize {
        self.particles.len()
    }

    /// Nothing more comes, and the last particle is gone.
    pub fn is_over(&self) -> bool {
        let ended = matches!(self.mode, Mode::Stopped | Mode::Over);
        ended && self.particles.is_empty() && self.asked == 0
    }

    /// `place` is the world matrix of the object, and `gravity` the one of the world.
    /// `repeat` starts an effect again that is over, to look at it in the editor.
    pub fn update(
        &mut self,
        settings: &ParticleSystem,
        place: Mat4,
        gravity: Vec3,
        delta: f32,
        repeat: bool,
    ) {
        let delta = delta.clamp(0.0, MAX_STEP);
        self.random.wake();
        let starts = self.mode == Mode::New && (settings.play_on_start || repeat);
        if starts || repeat && self.mode == Mode::Over && self.is_over() {
            self.play();
        }

        let mut fall = gravity * settings.gravity;
        if settings.local {
            let inverse = place.inverse();
            fall = if inverse.is_finite() { inverse.transform_vector3(fall) } else { Vec3::ZERO };
        }
        let slower = (-settings.drag.max(0.0) * delta).exp();
        self.particles.retain_mut(|particle| particle.advance(fall, slower, delta));

        let at_once =
            std::mem::take(&mut self.asked).saturating_add(self.next_bursts(settings, delta));
        let steady = self.owed.max(0.0) as u32;
        self.owed -= steady as f32;
        let last = self.last_place.replace(place).unwrap_or(place);
        let most = settings.max_particles.min(ParticleSystem::MAX_PARTICLES);
        let free = most.saturating_sub(self.particles.len() as u32);
        let at_once = at_once.min(free);
        for _ in 0..at_once {
            self.add(settings, &place, 0.0);
        }
        let steady = steady.min(free - at_once);
        for index in 0..steady {
            // spread over the frame, so a fast object leaves no gaps
            let part = (index as f32 + 0.5) / steady as f32;
            let place = if settings.local { place } else { last + (place - last) * part };
            self.add(settings, &place, delta * (1.0 - part));
        }
        self.bounds = self.find_bounds(settings);
    }

    /// Goes on in time. Returns how many particles appear at once.
    fn next_bursts(&mut self, settings: &ParticleSystem, delta: f32) -> u32 {
        let duration = settings.duration.max(SHORTEST_ROUND);
        let mut left = delta;
        let mut count = 0_u32;
        while left > 0.0 && self.mode == Mode::Playing {
            if std::mem::take(&mut self.bursts) {
                count = count.saturating_add(settings.burst);
            }
            let step = left.min((duration - self.time).max(0.0));
            self.owed += settings.rate.max(0.0) * step;
            self.time += step;
            left -= step;
            if self.time < duration {
                break;
            }
            self.time = 0.0;
            self.bursts = true;
            if !settings.looping {
                self.mode = Mode::Over;
            }
        }
        count
    }

    fn add(&mut self, settings: &ParticleSystem, place: &Mat4, age: f32) {
        let random = &mut self.random;
        let (mut position, mut direction) = start(settings, random);
        if !settings.local {
            position = place.transform_point3(position);
            direction = place.transform_vector3(direction).normalize_or(direction);
        }
        let velocity = direction * random.around(settings.speed, settings.speed_random);
        let lifetime = random.around(settings.lifetime, settings.lifetime_random);
        let angle = if settings.random_rotation { random.part() * TAU } else { 0.0 };
        self.particles.push(Particle {
            position: position + velocity * age,
            velocity,
            age,
            lifetime: lifetime.max(SHORTEST_LIFE),
            size: random.around(settings.size, settings.size_random),
            angle,
            spin: settings.spin.to_radians() * random.side(),
            frame: random.next(),
        });
    }

    fn find_bounds(&self, settings: &ParticleSystem) -> Option<[Vec3; 2]> {
        let largest = settings.sizes.keys.iter().map(|key| key.value.abs()).reduce(f32::max);
        // from the middle to a corner of a square
        let corner = largest.unwrap_or(1.0) * std::f32::consts::FRAC_1_SQRT_2;
        let stretch = settings.stretch.max(0.0) / 2.0;
        self.particles.iter().fold(None, |bounds, particle| {
            let reach = particle.size.abs() * corner + particle.velocity.length() * stretch;
            let (low, high) = (particle.position - reach, particle.position + reach);
            let [lowest, highest] = bounds.unwrap_or([low, high]);
            Some([lowest.min(low), highest.max(high)])
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(live: &mut LiveParticles, settings: &ParticleSystem, frames: usize) {
        for _ in 0..frames {
            live.update(settings, Mat4::IDENTITY, Vec3::NEG_Y * 10.0, 0.02, false);
        }
    }

    fn steady() -> ParticleSystem {
        ParticleSystem { lifetime: 1.0, lifetime_random: 0.0, rate: 100.0, ..Default::default() }
    }

    #[test]
    fn the_rate_and_the_lifetime_decide_how_many_there_are() {
        let mut live = LiveParticles::default();
        run(&mut live, &steady(), 25);
        assert!((49..=51).contains(&live.count()), "{}", live.count());
        run(&mut live, &steady(), 100);
        assert!((98..=101).contains(&live.count()), "{}", live.count());
        run(&mut live, &ParticleSystem { max_particles: 0, ..steady() }, 60);
        assert_eq!(live.count(), 0);

        let few = ParticleSystem { max_particles: 7, burst: 100, ..steady() };
        let mut live = LiveParticles::default();
        run(&mut live, &few, 3);
        assert_eq!(live.count(), 7);
    }

    #[test]
    fn a_burst_comes_once_in_every_round() {
        let round =
            ParticleSystem { rate: 0.0, burst: 5, duration: 0.5, lifetime: 10.0, ..steady() };
        let mut live = LiveParticles::default();
        run(&mut live, &round, 20);
        assert_eq!(live.count(), 5);
        run(&mut live, &round, 20);
        assert_eq!(live.count(), 10);

        let once = ParticleSystem { looping: false, lifetime: 0.6, ..round };
        let mut live = LiveParticles::default();
        run(&mut live, &once, 27);
        assert!(!live.is_playing(true) && live.count() == 5 && !live.is_over());
        run(&mut live, &once, 40);
        assert!(live.is_over());
        live.play();
        run(&mut live, &once, 1);
        assert_eq!(live.count(), 5);
        // in the editor it starts again by itself
        run(&mut live, &once, 80);
        live.update(&once, Mat4::IDENTITY, Vec3::ZERO, 0.02, true);
        assert_eq!(live.count(), 5);
    }

    #[test]
    fn a_stopped_system_still_throws_what_a_script_asks_for() {
        let quiet = ParticleSystem { play_on_start: false, ..steady() };
        let mut live = LiveParticles::default();
        run(&mut live, &quiet, 10);
        assert!(live.count() == 0 && !live.is_over());
        live.emit(20);
        run(&mut live, &quiet, 10);
        assert_eq!(live.count(), 20);
        live.clear();
        assert_eq!(live.count(), 0);
    }

    #[test]
    fn particles_fly_where_the_shape_points() {
        let mut random = Random(77);
        for flat in [false, true] {
            for shape in EmitShape::ALL {
                let settings = ParticleSystem { shape, flat, radius: 2.0, ..steady() };
                for _ in 0..200 {
                    let (place, direction) = start(&settings, &mut random);
                    assert!((direction.length() - 1.0).abs() < 1e-4);
                    assert!(place.length() <= 2.001);
                    if shape == EmitShape::Cone {
                        assert!(direction.angle_between(Vec3::Y) <= 20.1_f32.to_radians());
                    }
                    if flat {
                        assert_eq!((place.z, direction.z), (0.0, 0.0));
                    }
                }
            }
        }
    }

    #[test]
    fn world_particles_stay_and_local_ones_follow() {
        let still = ParticleSystem {
            rate: 0.0,
            burst: 1,
            radius: 0.0,
            speed: 0.0,
            gravity: 0.0,
            ..steady()
        };
        let far = Mat4::from_translation(Vec3::X * 9.0);
        for (local, x) in [(false, 9.0), (true, 0.0)] {
            let settings = ParticleSystem { local, ..still.clone() };
            let mut live = LiveParticles::default();
            live.update(&settings, far, Vec3::ZERO, 0.02, false);
            live.update(&settings, Mat4::IDENTITY, Vec3::ZERO, 0.02, false);
            assert_eq!(live.particles[0].position.x, x);
        }

        // gravity pulls down in the world, also when the object lies on its side
        let turned = Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let falling = ParticleSystem { local: true, gravity: 1.0, ..still };
        let mut live = LiveParticles::default();
        for _ in 0..20 {
            live.update(&falling, turned, Vec3::NEG_Y * 10.0, 0.02, false);
        }
        let place = turned.transform_point3(live.particles[0].position);
        assert!(place.y < -0.5 && place.x.abs() < 1e-3, "{place}");
        let [low, high] = live.bounds.unwrap();
        let position = live.particles[0].position;
        assert!(low.cmplt(position).all() && high.cmpgt(position).all());
    }

    #[test]
    fn strange_numbers_do_no_harm() {
        let strange = ParticleSystem {
            duration: 0.0,
            rate: f32::NAN,
            burst: u32::MAX,
            max_particles: 50,
            lifetime: -3.0,
            drag: -5.0,
            local: true,
            ..steady()
        };
        let mut live = LiveParticles::default();
        for _ in 0..5 {
            live.update(&strange, Mat4::ZERO, Vec3::NEG_Y, 7.0, true);
        }
        assert!(live.count() <= 50);
    }
}

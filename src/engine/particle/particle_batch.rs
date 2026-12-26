use std::rc::Rc;

use glam::{Mat4, Vec2, Vec3, Vec4};

use super::live_particles::Particle;
use super::{ParticleBlend, ParticleSystem};
use crate::EngineError;
use crate::render::{VertexArray, VertexBuffer, VertexLayout};
use crate::shader::Shader;
use crate::texture::Texture;

const VERTEX: &str = "#version 330 core
layout(location = 0) in vec3 center;
layout(location = 1) in vec3 toRight;
layout(location = 2) in vec3 toTop;
layout(location = 3) in float frame;
layout(location = 4) in vec4 tint;
uniform mat4 viewProjection;
uniform vec2 grid;
uniform vec2 inset;
out vec2 corner;
out vec2 uv;
out vec4 color;
const vec2 CORNERS[6] = vec2[](vec2(-1, -1), vec2(1, -1), vec2(1, 1),
                               vec2(-1, -1), vec2(1, 1), vec2(-1, 1));
void main() {
    corner = CORNERS[gl_VertexID];
    // the first row of frames is at the top, and the picture starts at the bottom
    vec2 cell = vec2(mod(frame, grid.x), grid.y - 1.0 - floor(frame / grid.x));
    vec2 inside = clamp(corner * 0.5 + 0.5, inset, 1.0 - inset);
    uv = (cell + inside) / grid;
    color = tint;
    gl_Position = viewProjection * vec4(center + toRight * corner.x + toTop * corner.y, 1.0);
}";
const FRAGMENT: &str = "#version 330 core
in vec2 corner;
in vec2 uv;
in vec4 color;
uniform sampler2D picture;
uniform bool hasPicture;
uniform float brightness;
out vec4 FragColor;
void main() {
    vec4 pixel;
    if (hasPicture) {
        pixel = texture(picture, uv);
        // the colors of the picture are multiplied by its alpha
        pixel.rgb /= max(pixel.a, 0.001);
    } else {
        pixel = vec4(1.0, 1.0, 1.0, smoothstep(0.0, 1.0, 1.0 - length(corner)));
    }
    FragColor = pixel * color * vec4(vec3(brightness), 1.0);
}";

/// Fewer particles are faster on one core, because starting a thread takes time too.
const PER_THREAD: usize = 4000;
const MOST_THREADS: usize = 8;

/// One particle as the shader reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Quad {
    center: Vec3,
    /// From the center to the right and to the top edge.
    right: Vec3,
    top: Vec3,
    frame: f32,
    color: [u8; 4],
}

/// How a camera looks at the particles.
pub(crate) struct ParticleView {
    pub view_projection: Mat4,
    pub right: Vec3,
    pub up: Vec3,
    pub front: Vec3,
}

/// Draws all particles of a system at once.
pub(crate) struct ParticleBatch {
    shader: Shader,
    vao: VertexArray,
    vbo: VertexBuffer,
    quads: Vec<Quad>,
    /// How far away each particle is in the high half, and its number in the low one.
    order: Vec<u64>,
}

fn color_bytes(color: Vec4) -> [u8; 4] {
    (color.clamp(Vec4::ZERO, Vec4::ONE) * 255.0).to_array().map(|part| (part + 0.5) as u8)
}

/// The edges of a particle that looks to the camera.
fn edges(
    particle: &Particle,
    velocity: Vec3,
    half: f32,
    stretch: f32,
    view: &ParticleView,
) -> [Vec3; 2] {
    if stretch > 0.0 {
        // only the part of its way that the camera sees
        let seen = velocity - view.front * velocity.dot(view.front);
        let speed = seen.length();
        if speed > 1e-4 {
            let along = seen / speed;
            return [along.cross(view.front) * half, along * (half + speed * stretch / 2.0)];
        }
    }
    if particle.angle == 0.0 {
        return [view.right * half, view.up * half];
    }
    let (sin, cos) = particle.angle.sin_cos();
    [(view.right * cos + view.up * sin) * half, (view.up * cos - view.right * sin) * half]
}

fn quad(
    system: &ParticleSystem,
    particle: &Particle,
    place: Option<&Mat4>,
    view: &ParticleView,
) -> Quad {
    let life = particle.life();
    let (mut center, mut velocity) = (particle.position, particle.velocity);
    if let Some(place) = place {
        center = place.transform_point3(center);
        velocity = place.transform_vector3(velocity);
    }
    let half = particle.size * system.sizes.at(life).unwrap_or(1.0) / 2.0;
    let [right, top] = edges(particle, velocity, half, system.stretch, view);
    let frames = system.frames();
    let frame = match system.random_frame {
        true => particle.frame % frames,
        false => ((life * frames as f32) as u32).min(frames - 1),
    };
    let color = system.color * system.colors.at(life).unwrap_or(Vec4::ONE);
    Quad { center, right, top, frame: frame as f32, color: color_bytes(color) }
}

/// A number that is small for a far particle, so sorting puts the far ones first.
fn far_first(depth: f32) -> u32 {
    let bits = depth.to_bits();
    // the negative numbers go the other way
    let rising = if bits >> 31 == 1 { !bits } else { bits | 1 << 31 };
    !rising
}

/// Fills the list on several cores when it is long.
fn fill(quads: &mut [Quad], quad_at: impl Fn(usize) -> Quad + Sync) {
    let cores = std::thread::available_parallelism().map_or(1, |cores| cores.get());
    let threads = (quads.len() / PER_THREAD).clamp(1, cores.min(MOST_THREADS));
    let size = quads.len().div_ceil(threads).max(1);
    let work = |start: usize, part: &mut [Quad]| {
        for (index, quad) in part.iter_mut().enumerate() {
            *quad = quad_at(start + index);
        }
    };
    let mut parts = quads.chunks_mut(size).enumerate();
    let first = parts.next();
    std::thread::scope(|scope| {
        for (index, part) in parts {
            let work = &work;
            scope.spawn(move || work(index * size, part));
        }
        if let Some((_, part)) = first {
            work(0, part);
        }
    });
}

impl ParticleBatch {
    pub fn new() -> Result<Self, EngineError> {
        let vao = VertexArray::default();
        let vbo = VertexBuffer::default();
        let mut layout = VertexLayout::floats(&[3, 3, 3, 1]);
        layout.push_byte(4);
        vao.add_repeated_buffer(&vbo, &layout, 0);
        vao.unbind();
        Ok(Self {
            shader: Shader::from_source("Particle", VERTEX, FRAGMENT)?,
            vao,
            vbo,
            quads: Vec::new(),
            order: Vec::new(),
        })
    }

    /// `texture` is None for a soft dot.
    pub fn draw(
        &mut self,
        system: &ParticleSystem,
        place: &Mat4,
        view: &ParticleView,
        texture: Option<Rc<Texture>>,
        sharpness: u32,
    ) {
        let place = system.local.then_some(place);
        let particles = &system.live.particles;
        self.quads.resize(particles.len(), Quad::default());
        if system.blend == ParticleBlend::Normal {
            // the farthest first, the near ones cover them
            let depth = |particle: &Particle| {
                let position = particle.position;
                place.map_or(position, |place| place.transform_point3(position)).dot(view.front)
            };
            let keys = particles.iter().map(|particle| u64::from(far_first(depth(particle))));
            self.order.clear();
            self.order.extend(keys.zip(0..).map(|(key, index)| key << 32 | index));
            self.order.sort_unstable();
            let order = &self.order;
            // the low half is the number of the particle
            let particle_at = |index: usize| &particles[order[index] as u32 as usize];
            fill(&mut self.quads, |index| quad(system, particle_at(index), place, view));
        } else {
            fill(&mut self.quads, |index| quad(system, &particles[index], place, view));
        }
        self.vbo.upload(&self.quads, gl::STREAM_DRAW);

        self.shader.bind();
        let uniforms = self.shader.uniforms();
        let grid = Vec2::new(system.columns.max(1) as f32, system.rows.max(1) as f32);
        let mut inset = Vec2::ZERO;
        if let Some(texture) = &texture {
            texture.bind_sharp(0, sharpness);
            // smooth pixels are mixed with their neighbors
            let pixels = Vec2::new(texture.width() as f32, texture.height() as f32) / grid;
            inset = if system.pixel_art { 0.01 } else { 0.5 } / pixels.max(Vec2::ONE);
        }
        uniforms.set_mat4("viewProjection", &view.view_projection);
        uniforms.set_vec2("grid", grid);
        uniforms.set_vec2("inset", inset);
        uniforms.set_int("picture", 0);
        uniforms.set_bool("hasPicture", texture.is_some());
        uniforms.set_float("brightness", system.brightness.max(0.0));
        self.vao.draw_repeated(6, self.quads.len());
    }
}

#[cfg(test)]
mod tests {
    use super::super::{LiveParticles, OverLife};
    use super::*;

    const VIEW: ParticleView = ParticleView {
        view_projection: Mat4::IDENTITY,
        right: Vec3::X,
        up: Vec3::Y,
        front: Vec3::NEG_Z,
    };

    fn one(system: &ParticleSystem) -> Particle {
        let mut live = LiveParticles::default();
        live.emit(1);
        live.update(system, Mat4::IDENTITY, Vec3::ZERO, 0.0, false);
        live.particles[0]
    }

    #[test]
    fn far_particles_are_drawn_first() {
        let depths = [f32::MAX, 20.0, 0.5, 0.0, -0.5, -20.0];
        assert!(depths.map(far_first).is_sorted());
    }

    #[test]
    fn all_cores_fill_one_list() {
        for count in [0, 1, PER_THREAD * 3 + 7] {
            let mut quads = vec![Quad::default(); count];
            fill(&mut quads, |index| Quad { frame: index as f32, ..Default::default() });
            assert!(quads.iter().enumerate().all(|(index, quad)| quad.frame == index as f32));
        }
    }

    #[test]
    fn a_quad_follows_the_life_of_its_particle() {
        let system = ParticleSystem {
            size: 2.0,
            size_random: 0.0,
            speed_random: 0.0,
            angle: 0.0,
            columns: 4,
            rows: 2,
            sizes: OverLife::line(1.0, 3.0),
            colors: OverLife::line(Vec4::ONE, Vec4::ZERO),
            ..Default::default()
        };
        let mut particle = one(&system);
        particle.age = particle.lifetime / 2.0;
        let shown = quad(&system, &particle, None, &VIEW);
        assert_eq!((shown.right, shown.top), (Vec3::X * 2.0, Vec3::Y * 2.0));
        assert_eq!((shown.frame, shown.color), (4.0, [128; 4]));
        assert_eq!(size_of::<Quad>(), 44);

        // it flies up with a speed of 2
        let stretched = ParticleSystem { stretch: 0.5, ..system };
        let shown = quad(&stretched, &particle, None, &VIEW);
        assert!((shown.top - Vec3::Y * 2.5).length() < 1e-4, "{shown:?}");
        assert!((shown.right.length() - 2.0).abs() < 1e-4);
    }
}

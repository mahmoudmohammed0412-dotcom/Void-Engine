//! From the light of the scene to the colors of the screen, with a glow around bright things.

use std::cell::OnceCell;

use glam::{Vec2, Vec3};

use super::{Effects, FrameBuffer, VertexArray};
use crate::EngineError;
use crate::shader::Shader;
use crate::texture::{Texture, TextureFormat};

/// One triangle that covers the whole picture.
const VERTEX: &str = "#version 330 core
out vec2 place;
void main()
{
    place = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
    gl_Position = vec4(place * 2.0 - 1.0, 0.0, 1.0);
}";

/// The start of every shader here.
const COMMON: &str = include_str!("post.glsl");

/// Keeps only what is brighter than the threshold.
const BRIGHT: &str = "
uniform float exposure;
uniform float threshold;
void main()
{
    vec3 sum = vec3(0.0);
    float parts = 0.0;
    for (int i = 0; i < 4; i++)
    {
        vec2 corner = vec2(i % 2, i / 2) * 2.0 - 1.0;
        vec3 color = readLight(place + corner * pixel, exposure);
        float bright = brightest(color);
        color *= max(bright - threshold, 0.0) / max(bright, 0.0001);
        // a single bright pixel would flicker when it moves
        float part = 1.0 / (1.0 + brightest(color));
        sum += color * part;
        parts += part;
    }
    FragColor = vec4(sum / parts, 1.0);
}";

const SMALLER: &str = "
void main()
{
    vec3 sum = texture(picture, place).rgb * 4.0;
    for (int i = 0; i < 4; i++)
        sum += texture(picture, place + (vec2(i % 2, i / 2) * 2.0 - 1.0) * pixel).rgb;
    FragColor = vec4(sum / 8.0, 1.0);
}";

const LARGER: &str = "
void main()
{
    vec3 sum = vec3(0.0);
    for (int x = -1; x <= 1; x++)
        for (int y = -1; y <= 1; y++)
            sum += texture(picture, place + vec2(x, y) * pixel).rgb
                * float((2 - abs(x)) * (2 - abs(y)));
    FragColor = vec4(sum / 16.0, 1.0);
}";

/// Pulls the bright places near the sun away from it.
const SHAFTS: &str = "
uniform vec2 sun;
uniform float shape;    // the width of the picture for a height of 1
const int STEPS = 40;
void main()
{
    vec2 way = (sun - place) * 0.85 / float(STEPS);
    vec2 at = place + way * fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))));
    vec3 sum = vec3(0.0);
    float left = 1.0;
    for (int i = 0; i < STEPS; i++)
    {
        vec2 away = (at - sun) * vec2(shape, 1.0);
        // only the light around the sun, not every bright thing
        sum += min(texture(picture, at).rgb, 6.0) * left * exp(-dot(away, away) * 18.0);
        left *= 0.965;
        at += way;
    }
    FragColor = vec4(sum / float(STEPS), 1.0);
}";

const FINISH: &str = "
uniform sampler2D glowPicture;
uniform sampler2D shaftPicture;
uniform float shafts;
uniform float flare;
uniform vec2 sun;
uniform float shape;
uniform float contrast;
uniform float saturation;
uniform vec3 tint;
uniform float vignette;
uniform float speedBlur;
uniform float fringe;
uniform float grain;
uniform float time;
uniform float exposure;
uniform float glow;
uniform bool softHighlights;

// colors up to START stay the same, brighter ones come closer and closer to white
const float START = 0.8;
vec3 soften(vec3 color)
{
    float bright = brightest(color);
    if (bright <= START)
        return color;
    float rest = 1.0 - START;
    float shown = 1.0 - rest * rest / (bright + rest - START);
    float white = 1.0 - 1.0 / (0.06 * (bright - shown) + 1.0);
    return mix(color * shown / bright, vec3(shown), white);
}

float random(vec2 p)
{
    return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715))));
}

// the picture, as a lens with these faults shows it
vec3 readPicture()
{
    vec2 side = place - 0.5;
    float far = dot(side, side) * 2.0;
    if (speedBlur > 0.0 && far > 0.02)
    {
        vec3 sum = vec3(0.0);
        float start = random(gl_FragCoord.xy);
        for (int i = 0; i < 8; i++)
            sum += readLight(place - side * far * speedBlur * 0.2 * (float(i) + start) / 8.0, exposure);
        return sum / 8.0;
    }
    vec3 color = readLight(place, exposure);
    if (fringe > 0.0)
    {
        vec2 shift = side * far * fringe * 0.012;
        color.r = readLight(place + shift, exposure).r;
        color.b = readLight(place - shift, exposure).b;
    }
    return color;
}

// round spots on the line from the sun through the middle
vec3 readFlare()
{
    vec3 sum = vec3(0.0);
    vec3 light = textureLod(shaftPicture, clamp(sun, 0.0, 1.0), 0.0).rgb;
    for (int i = 0; i < 6; i++)
    {
        float along = float(i) * 0.37 - 0.55;
        vec2 center = mix(sun, vec2(0.5), 1.0 + along);
        float size = 0.02 + 0.035 * fract(float(i) * 0.618 + 0.2);
        float away = length((place - center) * vec2(shape, 1.0)) / size;
        float disc = smoothstep(1.0, 0.8, away) * (0.35 + 0.65 * away * away);
        vec3 color = 0.5 + 0.5 * cos(float(i) * 1.7 + vec3(0.0, 2.1, 4.2));
        sum += disc * mix(vec3(0.6), color, 0.7);
    }
    vec2 away = (place - sun) * vec2(shape, 1.0);
    // a long line to both sides
    sum += vec3(0.35, 0.55, 1.0) * exp(-abs(away.y) * 220.0) * exp(-abs(away.x) * 3.5) * 1.2;
    return sum * light;
}

void main()
{
    vec3 color = readPicture();
    if (glow > 0.0)
        color += texture(glowPicture, place).rgb * glow;
    if (shafts > 0.0)
        color += texture(shaftPicture, place).rgb * shafts;
    if (flare > 0.0)
        color += readFlare() * flare;
    color *= tint;
    vec2 corner = (place - 0.5) * vec2(mix(1.0, shape, 0.5), 1.0);
    color *= mix(1.0, smoothstep(0.95, 0.25, length(corner)), clamp(vignette, 0.0, 1.0));
    color = softHighlights ? soften(color) : min(color, 1.0);
    color = pow(color, vec3(1.0 / 2.2));
    if (contrast != 1.0)
        color = (color - 0.5) * contrast + 0.5;
    if (saturation != 1.0)
        color = mix(vec3(dot(color, vec3(0.2126, 0.7152, 0.0722))), color, saturation);
    if (grain > 0.0)
        color += (random(gl_FragCoord.xy + fract(time) * 617.0) - 0.5) * grain * 0.1;
    color = clamp(color, 0.0, 1.0);
    // hides the steps in a soft glow, and is too small to change an exact color
    color += (random(gl_FragCoord.xy) - 0.5) * 0.9 / 255.0;
    FragColor = vec4(color, 1.0);
}";

/// How many times the glow gets smaller. More is a wider glow.
const LEVELS: usize = 6;
/// The smallest picture that is still made.
const MIN_SIZE: u32 = 4;

fn shape_of(picture: &Texture) -> f32 {
    picture.width() as f32 / picture.height().max(1) as f32
}

/// The size of each glow picture, the largest first.
fn glow_sizes((width, height): (u32, u32)) -> Vec<(u32, u32)> {
    (1..=LEVELS as u32)
        .map(|level| (width >> level, height >> level))
        .take_while(|(width, height)| (*width).min(*height) >= MIN_SIZE)
        .collect()
}

/// Where the sun is in the picture, from 0 to 1. It can be a little outside.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SunSpot {
    pub place: Vec2,
    /// 0 when it is too far outside.
    pub strength: f32,
}

impl SunSpot {
    /// `place` is the direction to the sun, multiplied by the matrices of the camera.
    pub fn new(place: glam::Vec4) -> Option<Self> {
        if place.w <= 1e-4 {
            return None;
        }
        let place = place.truncate().truncate() / place.w;
        let outside = (place.abs().max_element() - 1.0).max(0.0);
        let strength = 1.0 - outside / 0.6;
        (strength > 0.0).then_some(Self { place: place * 0.5 + 0.5, strength })
    }
}

/// What is not in the settings.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Moment {
    /// None when it is behind the camera.
    pub sun: Option<SunSpot>,
    pub time: f32,
}

pub(super) struct Post {
    bright: Shader,
    smaller: Shader,
    larger: Shader,
    shafts: Shader,
    finish: Shader,
    /// OpenGL needs one, also when it is empty.
    vao: VertexArray,
    glow: Vec<FrameBuffer>,
    /// The bright places, and the rays of light. Made when they are used the first time.
    rays: OnceCell<Option<[FrameBuffer; 2]>>,
    finished: FrameBuffer,
}

impl Post {
    /// `size` is the one of the pictures it gets.
    pub fn new(size: (u32, u32)) -> Result<Self, EngineError> {
        let shader =
            |name: &str, code: &str| Shader::from_source(name, VERTEX, &format!("{COMMON}{code}"));
        let glow = glow_sizes(size)
            .into_iter()
            .map(|(width, height)| FrameBuffer::only_color(width, height, TextureFormat::Rgb11F));
        Ok(Self {
            bright: shader("Bright", BRIGHT)?,
            smaller: shader("Smaller", SMALLER)?,
            larger: shader("Larger", LARGER)?,
            shafts: shader("Shafts", SHAFTS)?,
            finish: shader("Finish", FINISH)?,
            vao: VertexArray::default(),
            glow: glow.collect::<Result<_, _>>()?,
            rays: OnceCell::new(),
            finished: FrameBuffer::only_color(size.0, size.1, TextureFormat::Rgba8)?,
        })
    }

    pub fn finished(&self) -> &FrameBuffer {
        &self.finished
    }

    /// Reads `from` and fills `to`.
    fn pass(&self, shader: &Shader, from: &Texture, to: &FrameBuffer) {
        shader.bind();
        from.bind(0);
        let uniforms = shader.uniforms();
        uniforms.set_int("picture", 0);
        if uniforms.has_uniform("pixel") {
            let size = Vec2::new(from.width() as f32, from.height() as f32);
            uniforms.set_vec2("pixel", size.recip());
        }
        to.fill(|| self.vao.draw_arrays(gl::TRIANGLES, 3));
    }

    /// Fills `finished`, then goes back to the window.
    pub fn apply(
        &self,
        light: &Texture,
        effects: &Effects,
        moment: Moment,
        window_size: (u32, u32),
    ) {
        let depth_test = unsafe { gl::IsEnabled(gl::DEPTH_TEST) == gl::TRUE };
        unsafe {
            gl::Disable(gl::DEPTH_TEST);
            gl::Disable(gl::BLEND);
        }
        let exposure = effects.exposure.max(0.0);
        let mut glow = effects.glow.max(0.0);
        match self.glow.first() {
            Some(first) if glow > 0.0 => {
                self.draw_glow(light, exposure, effects.glow_threshold.max(0.0));
                first.color().bind(1);
                // each level added its light
                glow /= self.glow.len() as f32;
            }
            _ => glow = 0.0,
        }

        let wants_sun = effects.sun_shafts > 0.0 || effects.lens_flare > 0.0;
        let sun = moment.sun.filter(|sun| wants_sun && self.draw_shafts(light, exposure, sun));
        let strength = sun.map_or(0.0, |sun| sun.strength);

        self.finish.bind();
        let uniforms = self.finish.uniforms();
        uniforms.set_int("shaftPicture", 2);
        uniforms.set_float("shafts", effects.sun_shafts.max(0.0) * strength);
        uniforms.set_float("flare", effects.lens_flare.max(0.0) * strength);
        uniforms.set_vec2("sun", sun.map_or(Vec2::ZERO, |sun| sun.place));
        uniforms.set_float("shape", shape_of(light));
        uniforms.set_float("contrast", effects.contrast.max(0.0));
        uniforms.set_float("saturation", effects.saturation.max(0.0));
        uniforms.set_vec3("tint", effects.tint.max(Vec3::ZERO));
        uniforms.set_float("vignette", effects.vignette.max(0.0));
        uniforms.set_float("speedBlur", effects.speed_blur.clamp(0.0, 5.0));
        uniforms.set_float("fringe", effects.fringe.max(0.0));
        uniforms.set_float("grain", effects.grain.max(0.0));
        uniforms.set_float("time", moment.time);
        uniforms.set_int("glowPicture", 1);
        uniforms.set_float("exposure", exposure);
        uniforms.set_float("glow", glow);
        uniforms.set_bool("softHighlights", effects.soft_highlights);
        self.pass(&self.finish, light, &self.finished);
        unsafe {
            gl::BindFramebuffer(gl::FRAMEBUFFER, 0);
            gl::Viewport(0, 0, window_size.0 as i32, window_size.1 as i32);
            if depth_test {
                gl::Enable(gl::DEPTH_TEST);
            }
        }
    }

    /// False when the graphics card can not make the pictures.
    fn draw_shafts(&self, light: &Texture, exposure: f32, sun: &SunSpot) -> bool {
        let rays = self.rays.get_or_init(|| {
            let part = |size: u32| (size / 4).max(1);
            let (width, height) = (part(light.width()), part(light.height()));
            let picture = || FrameBuffer::only_color(width, height, TextureFormat::Rgb11F);
            picture().and_then(|bright| Ok([bright, picture()?])).ok()
        });
        let Some([bright, rays]) = rays else { return false };
        self.bright.bind();
        self.bright.uniforms().set_float("exposure", exposure);
        self.bright.uniforms().set_float("threshold", 1.0);
        self.pass(&self.bright, light, bright);
        self.shafts.bind();
        self.shafts.uniforms().set_vec2("sun", sun.place);
        self.shafts.uniforms().set_float("shape", shape_of(light));
        self.pass(&self.shafts, bright.color(), rays);
        rays.color().bind(2);
        true
    }

    /// Smaller and smaller pictures of the bright things, and then all of them together.
    fn draw_glow(&self, light: &Texture, exposure: f32, threshold: f32) {
        self.bright.bind();
        self.bright.uniforms().set_float("exposure", exposure);
        self.bright.uniforms().set_float("threshold", threshold);
        self.pass(&self.bright, light, &self.glow[0]);
        for pair in self.glow.windows(2) {
            self.pass(&self.smaller, pair[0].color(), &pair[1]);
        }
        unsafe {
            gl::Enable(gl::BLEND);
            gl::BlendFunc(gl::ONE, gl::ONE);
        }
        for pair in self.glow.windows(2).rev() {
            self.pass(&self.larger, pair[1].color(), &pair[0]);
        }
        unsafe { gl::Disable(gl::BLEND) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sun_has_a_place_only_in_front_of_the_camera() {
        let spot = |x, y, w| SunSpot::new(glam::Vec4::new(x, y, 0.0, w));
        let middle = spot(0.0, 0.0, 1.0).unwrap();
        assert_eq!((middle.place, middle.strength), (Vec2::splat(0.5), 1.0));
        assert_eq!(spot(2.0, 1.0, 2.0).unwrap().place, Vec2::new(1.0, 0.75));
        assert!(spot(0.0, 0.0, -1.0).is_none() && spot(5.0, 0.0, 1.0).is_none());
    }

    #[test]
    fn the_glow_pictures_get_smaller_until_they_are_tiny() {
        let sizes = glow_sizes((1600, 900));
        assert_eq!((sizes[0], sizes.len()), ((800, 450), LEVELS));
        assert_eq!(glow_sizes((40, 20)), [(20, 10), (10, 5)]);
        assert!(glow_sizes((3, 900)).is_empty());
    }
}

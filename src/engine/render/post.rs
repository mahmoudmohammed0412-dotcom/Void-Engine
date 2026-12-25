//! From the light of the scene to the colors of the screen, with a glow around bright things.

use glam::Vec2;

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

const FINISH: &str = "
uniform sampler2D glowPicture;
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

void main()
{
    vec3 color = readLight(place, exposure);
    if (glow > 0.0)
        color += texture(glowPicture, place).rgb * glow;
    color = softHighlights ? soften(color) : min(color, 1.0);
    color = pow(color, vec3(1.0 / 2.2));
    // hides the steps in a soft glow, and is too small to change an exact color
    color += (random(gl_FragCoord.xy) - 0.5) * 0.9 / 255.0;
    FragColor = vec4(color, 1.0);
}";

/// How many times the glow gets smaller. More is a wider glow.
const LEVELS: usize = 6;
/// The smallest picture that is still made.
const MIN_SIZE: u32 = 4;

/// The size of each glow picture, the largest first.
fn glow_sizes((width, height): (u32, u32)) -> Vec<(u32, u32)> {
    (1..=LEVELS as u32)
        .map(|level| (width >> level, height >> level))
        .take_while(|(width, height)| (*width).min(*height) >= MIN_SIZE)
        .collect()
}

pub(super) struct Post {
    bright: Shader,
    smaller: Shader,
    larger: Shader,
    finish: Shader,
    /// OpenGL needs one, also when it is empty.
    vao: VertexArray,
    glow: Vec<FrameBuffer>,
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
            finish: shader("Finish", FINISH)?,
            vao: VertexArray::default(),
            glow: glow.collect::<Result<_, _>>()?,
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
    pub fn apply(&self, light: &Texture, effects: &Effects, window_size: (u32, u32)) {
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

        self.finish.bind();
        let uniforms = self.finish.uniforms();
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
    fn the_glow_pictures_get_smaller_until_they_are_tiny() {
        let sizes = glow_sizes((1600, 900));
        assert_eq!((sizes[0], sizes.len()), ((800, 450), LEVELS));
        assert_eq!(glow_sizes((40, 20)), [(20, 10), (10, 5)]);
        assert!(glow_sizes((3, 900)).is_empty());
    }
}

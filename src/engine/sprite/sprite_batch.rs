use std::rc::Rc;

use glam::{Mat4, Vec2, Vec3};

use super::SpriteRender;
use crate::EngineError;
use crate::render::{VertexArray, VertexBuffer, VertexLayout};
use crate::shader::Shader;
use crate::texture::{FilterMode, Texture};

const VERTEX: &str = "#version 330 core
layout(location = 0) in vec3 aPos;
layout(location = 1) in vec2 aUv;
layout(location = 2) in vec4 aColor;
uniform mat4 viewProjection;
out vec2 uv;
out vec4 color;
void main() {
    uv = aUv;
    color = aColor;
    gl_Position = viewProjection * vec4(aPos, 1.0);
}";
const FRAGMENT: &str = "#version 330 core
in vec2 uv;
in vec4 color;
uniform sampler2D picture;
out vec4 FragColor;
void main() {
    vec4 pixel = texture(picture, uv);
    // the colors of the picture are multiplied by its alpha
    FragColor = vec4(pixel.rgb / max(pixel.a, 0.001), pixel.a) * color;
}";

/// Position, uv, color.
const LAYOUT: [i32; 3] = [3, 2, 4];
type Vertex = [f32; 9];
const CORNERS: usize = 6;

/// Sprites after each other with the same picture.
struct Run {
    texture: Rc<Texture>,
    sprites: usize,
}

/// Collects sprites from the back to the front, and draws the neighbors with the same picture
/// together.
pub(crate) struct SpriteBatch {
    shader: Shader,
    vao: VertexArray,
    vbo: VertexBuffer,
    white: Rc<Texture>,
    vertices: Vec<Vertex>,
    runs: Vec<Run>,
}

fn quad(sprite: &SpriteRender, matrix: &Mat4, strength: f32, inset: Vec2) -> [Vertex; CORNERS] {
    let half = sprite.size / 2.0;
    let part = sprite.picture_part(inset);
    let color = sprite.color.to_array();
    [(0, 0), (1, 0), (1, 1), (0, 0), (1, 1), (0, 1)].map(|(x, y)| {
        let side = Vec2::new(x as f32, y as f32) * 2.0 - 1.0;
        let Vec3 { x: px, y: py, z: pz } = matrix.transform_point3((side * half).extend(0.0));
        let [r, g, b, a] = color;
        let a = a * strength;
        [px, py, pz, part[x].x, part[y].y, r, g, b, a]
    })
}

impl SpriteBatch {
    pub fn new() -> Result<Self, EngineError> {
        let vao = VertexArray::default();
        let vbo = VertexBuffer::default();
        vao.add_buffer(&vbo, &VertexLayout::floats(&LAYOUT), 0);
        vao.unbind();
        Ok(Self {
            shader: Shader::from_source("Sprite", VERTEX, FRAGMENT)?,
            vao,
            vbo,
            white: Rc::new(Texture::from_gray(&[255], 1, 1, FilterMode::Nearest)),
            vertices: Vec::new(),
            runs: Vec::new(),
        })
    }

    /// `texture` is None for a plain rectangle.
    /// `strength` is how solid an effect shows it, from 0 to 1.
    pub fn add(
        &mut self,
        sprite: &SpriteRender,
        matrix: &Mat4,
        strength: f32,
        texture: Option<Rc<Texture>>,
    ) {
        let texture = texture.unwrap_or_else(|| self.white.clone());
        // half a pixel, because smooth pixels are mixed with their neighbors
        let inset = if sprite.pixel_art { 0.01 } else { 0.5 };
        let inset = inset / Vec2::new(texture.width() as f32, texture.height() as f32);
        self.vertices.extend(quad(sprite, matrix, strength, inset));
        match self.runs.last_mut().filter(|run| Rc::ptr_eq(&run.texture, &texture)) {
            Some(run) => run.sprites += 1,
            None => self.runs.push(Run { texture, sprites: 1 }),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.runs.is_empty()
    }

    /// Draws what was added and forgets it. Returns the number of draw calls.
    pub fn draw(&mut self, view_projection: &Mat4, sharpness: u32) -> usize {
        self.vbo.upload(&self.vertices, gl::STREAM_DRAW);
        self.vertices.clear();
        self.shader.bind();
        self.shader.uniforms().set_mat4("viewProjection", view_projection);
        self.shader.uniforms().set_int("picture", 0);
        let mut first = 0;
        for run in &self.runs {
            run.texture.bind_sharp(0, sharpness);
            let count = run.sprites * CORNERS;
            self.vao.draw_part(first, count);
            first += count;
        }
        let draw_calls = self.runs.len();
        self.runs.clear();
        draw_calls
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quad_has_the_size_of_the_sprite() {
        let sprite = SpriteRender { size: Vec2::new(4.0, 2.0), ..Default::default() };
        let matrix = Mat4::from_translation(Vec3::new(10.0, 0.0, 3.0));
        let corners = quad(&sprite, &matrix, 1.0, Vec2::ZERO);
        assert_eq!(corners[0][..5], [8.0, -1.0, 3.0, 0.0, 0.0]);
        assert_eq!(corners[2][..5], [12.0, 1.0, 3.0, 1.0, 1.0]);
        assert_eq!(LAYOUT.iter().sum::<i32>() as usize, corners[0].len());
    }
}

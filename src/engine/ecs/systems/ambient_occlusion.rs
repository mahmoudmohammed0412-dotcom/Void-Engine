//! Less light gets into corners and under things. It is found in the depth of the picture, and
//! drawn between the solid objects and everything else (SSAO).

use std::collections::HashMap;

use glam::{Mat4, Vec2};

use super::screen_effects::{MOST_IDLE, VERTEX, distance_line};
use crate::EngineError;
use crate::ecs::Scene;
use crate::render::{DepthCopy, FrameBuffer, VertexArray};
use crate::shader::{Shader, ShaderGlobalContext};
use crate::texture::TextureFormat;

/// Finds how much the things around each pixel cover it. 1 is an open place.
const FIND: &str = "#version 330 core
in vec2 place;
out vec4 FragColor;
uniform sampler2D depthPicture;
uniform mat4 toView;
uniform vec2 zoom;          // how many parts of the picture 1 unit is, at the distance 1
uniform bool flat_;         // things far away are as big as close ones
uniform float radius;
uniform float exactness;    // how wrong the depth is, at the distance 1
const int SAMPLES = 14;
const int TURNS[16] = int[16](0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5);
vec3 at(vec2 where)
{
    // the middle of a pixel, because its depth is only right there
    vec2 size = vec2(textureSize(depthPicture, 0));
    where = (floor(clamp(where, 0.0, 0.99999) * size) + 0.5) / size;
    vec4 found = toView * vec4(vec3(where, texture(depthPicture, where).r) * 2.0 - 1.0, 1.0);
    return found.xyz / found.w;
}
// How the surface goes on from here. The shorter step is on the same object.
vec3 slope(vec3 middle, vec2 place, vec2 pixel)
{
    vec3 after = at(place + pixel) - middle;
    vec3 before = middle - at(place - pixel);
    // there is nothing outside the picture
    if (any(greaterThanEqual(place + pixel, vec2(1.0))))
        return before;
    if (any(lessThan(place - pixel, vec2(0.0))))
        return after;
    return dot(after, after) < dot(before, before) ? after : before;
}
void main()
{
    FragColor = vec4(1.0);
    if (texture(depthPicture, place).r >= 1.0)
        return;
    // the border of two pixels, so a small step decides for one of them
    vec2 pixel = 1.0 / vec2(textureSize(depthPicture, 0));
    vec2 place = place + pixel * 0.25;
    vec3 middle = at(place);
    float far = max(-middle.z, 0.0001);
    float wrong = far * far * exactness;
    vec2 reach = min(zoom * radius / (flat_ ? 1.0 : far), vec2(0.2));
    if (reach.y < pixel.y * 2.0 || wrong > radius * 0.5)
        return;
    vec3 across = slope(middle, place, vec2(pixel.x, 0.0));
    vec3 upward = slope(middle, place, vec2(0.0, pixel.y));
    vec3 normal = normalize(cross(across, upward));

    ivec2 tile = ivec2(gl_FragCoord.xy) & 3;
    float turn = float(TURNS[tile.y * 4 + tile.x]) / 16.0;
    float covered = 0.0;
    for (int index = 0; index < SAMPLES; index++)
    {
        float part = (float(index) + 0.5 + turn * 0.5) / float(SAMPLES);
        float angle = float(index) * 2.39996 + turn * 6.28318;
        vec3 way = (at(place + vec2(cos(angle), sin(angle)) * part * reach) - middle) / radius;
        float size = length(way) + 0.0001;
        float near = max(1.0 - size * size, 0.0);
        // how high it stands over the surface, from 0 to 1
        float above = (dot(way, normal) - wrong / radius * 2.0) / size - 0.1;
        covered += near * near * max(above, 0.0);
    }
    FragColor = vec4(clamp(1.0 - covered * 6.0 / float(SAMPLES), 0.0, 1.0));
}";

/// Smooths the small picture without crossing the edges of objects, and darkens the big one.
const PUT: &str = "#version 330 core
in vec2 place;
out vec4 FragColor;
uniform sampler2D covered;
uniform sampler2D depthPicture;
uniform float lineA;
uniform float lineB;
uniform float strength;
float away(float depth)
{
    return lineB / (depth * 2.0 - 1.0 + lineA);
}
void main()
{
    float own = away(texture(depthPicture, place).r);
    vec2 size = vec2(textureSize(covered, 0));
    ivec2 first = ivec2(floor(place * size - 1.5));
    float sum = 0.0;
    float parts = 0.0;
    for (int x = 0; x < 4; x++)
        for (int y = 0; y < 4; y++)
        {
            ivec2 other = clamp(first + ivec2(x, y), ivec2(0), ivec2(size) - 1);
            float distance = away(texture(depthPicture, (vec2(other) + 0.5) / size).r);
            float part = exp(-abs(distance - own) / max(abs(own), 0.001) * 40.0) + 0.0001;
            sum += texelFetch(covered, other, 0).r * part;
            parts += part;
        }
    float light = pow(clamp(sum / parts, 0.0, 1.0), strength);
    // the picture has the colors of a screen, not the ones of light
    FragColor = vec4(vec3(pow(light, 1.0 / 2.2)), 1.0);
}";

struct Tools {
    find: Shader,
    put: Shader,
    /// OpenGL needs one, also when it is empty.
    vao: VertexArray,
}

/// The pictures for one size.
struct View {
    depth: DepthCopy,
    covered: FrameBuffer,
    idle: u32,
}

#[derive(Default)]
pub(super) struct AmbientOcclusion {
    tools: Option<Tools>,
    views: HashMap<(u32, u32), View>,
    /// The graphics card could not do it, so it is not tried in every frame.
    failed: bool,
}

impl Tools {
    fn new() -> Result<Self, EngineError> {
        Ok(Self {
            find: Shader::from_source("Occlusion", VERTEX, FIND)?,
            put: Shader::from_source("OcclusionPut", VERTEX, PUT)?,
            vao: VertexArray::default(),
        })
    }

    fn draw(&self) {
        self.vao.draw_arrays(gl::TRIANGLES, 3);
    }
}

impl View {
    fn new((width, height): (u32, u32)) -> Result<Self, EngineError> {
        let half = |size: u32| size.div_ceil(2);
        Ok(Self {
            depth: DepthCopy::new((width, height))?,
            covered: FrameBuffer::only_color(half(width), half(height), TextureFormat::Rgba8)?,
            idle: 0,
        })
    }
}

/// How wrong the distance is because the depth has 24 bits, at the distance 1.
fn exactness(near: f32) -> f32 {
    2.0 / (near.max(1e-6) * (1 << 24) as f32)
}

impl AmbientOcclusion {
    /// Works on the frame buffer that is in use.
    pub fn draw(&mut self, scene: &Scene, globals: &ShaderGlobalContext, has_it: bool) {
        let effects = &scene.effects;
        let (strength, radius) = (effects.ambient_occlusion, effects.ambient_occlusion_radius);
        let is_on = strength > 0.0 && radius > 0.0 && radius.is_finite();
        if self.failed || !has_it || !is_on || scene.camera.for_probe {
            return;
        }
        let (mut target, mut area) = (0, [0; 4]);
        unsafe {
            gl::GetIntegerv(gl::DRAW_FRAMEBUFFER_BINDING, &mut target);
            gl::GetIntegerv(gl::VIEWPORT, area.as_mut_ptr());
        }
        // the depth of the window can not be read
        if target == 0 {
            return;
        }
        unsafe {
            gl::Disable(gl::DEPTH_TEST);
            gl::DepthMask(gl::FALSE);
        }
        let near = scene.camera.near;
        let result = self.draw_all(globals, near, (strength, radius), (target as u32, area));
        unsafe {
            gl::BindFramebuffer(gl::FRAMEBUFFER, target as u32);
            gl::Viewport(area[0], area[1], area[2], area[3]);
            gl::DepthFunc(gl::LESS);
            gl::Disable(gl::BLEND);
            gl::DepthMask(gl::TRUE);
            gl::Enable(gl::DEPTH_TEST);
        }
        if let Err(e) = result {
            report!(Error, "[Occlusion] {e}");
            self.failed = true;
        }
    }

    fn draw_all(
        &mut self,
        globals: &ShaderGlobalContext,
        near: f32,
        (strength, radius): (f32, f32),
        (target, area): (u32, [i32; 4]),
    ) -> Result<(), EngineError> {
        let size = (area[2].max(1) as u32, area[3].max(1) as u32);
        self.views.retain(|_, view| {
            view.idle += 1;
            view.idle < MOST_IDLE
        });
        if self.tools.is_none() {
            self.tools = Some(Tools::new()?);
        }
        let Some(tools) = &self.tools else { return Ok(()) };
        let view = match self.views.entry(size) {
            std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::hash_map::Entry::Vacant(entry) => entry.insert(View::new(size)?),
        };
        view.idle = 0;
        view.depth.take(target);

        let projection: &Mat4 = &globals.projection;
        let is_flat = projection.w_axis.w != 0.0;
        tools.find.bind();
        view.depth.bind(0);
        let uniforms = tools.find.uniforms();
        uniforms.set_int("depthPicture", 0);
        uniforms.set_float("depth", 0.0);
        uniforms.set_mat4("toView", &projection.inverse());
        uniforms.set_vec2("zoom", Vec2::new(projection.x_axis.x, projection.y_axis.y) / 2.0);
        uniforms.set_bool("flat_", is_flat);
        uniforms.set_float("radius", radius);
        uniforms.set_float("exactness", if is_flat { 0.0 } else { exactness(near) });
        view.covered.fill(|| tools.draw());

        unsafe {
            gl::BindFramebuffer(gl::FRAMEBUFFER, target);
            gl::Viewport(area[0], area[1], area[2], area[3]);
            // multiplies the colors that are there
            gl::Enable(gl::BLEND);
            gl::BlendFuncSeparate(gl::ZERO, gl::SRC_COLOR, gl::ZERO, gl::ONE);
            // not on the sky
            gl::Enable(gl::DEPTH_TEST);
            gl::DepthFunc(gl::GREATER);
        }
        tools.put.bind();
        view.covered.color().bind(0);
        view.depth.bind(1);
        let uniforms = tools.put.uniforms();
        uniforms.set_int("covered", 0);
        uniforms.set_int("depthPicture", 1);
        uniforms.set_float("depth", 1.0);
        uniforms.set_float("strength", strength);
        let line = distance_line(projection);
        uniforms.set_float("lineA", line.x);
        uniforms.set_float("lineB", line.y);
        tools.draw();
        Ok(())
    }
}

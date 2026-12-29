//! Materials that cover the whole picture, such as clouds. They are drawn between the solid and the
//! see-through objects.

use std::any::TypeId;
use std::collections::HashMap;

use glam::{Mat4, Vec2, Vec3};

use crate::component::Material;
use crate::ecs::Scene;
use crate::ecs::manager::EngineObject;
use crate::profiler::DrawCounts;
use crate::render::{DepthCopy, FrameBuffer, ScreenEffect, VertexArray};
use crate::shader::{Shader, ShaderGlobalContext};
use crate::texture::{Texture, TextureFormat};
use crate::{EngineContext, EngineError};

/// `depth` is where the triangle is, for the depth test.
pub(super) const VERTEX: &str = "#version 330 core
uniform float depth;
out vec2 place;
void main()
{
    place = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
    gl_Position = vec4(place * 2.0 - 1.0, depth, 1.0);
}";

/// Mixes the new picture with the last one, at the place where it was then.
const SMOOTH: &str = "#version 330 core
in vec2 place;
out vec4 FragColor;
uniform sampler2D fresh;
uniform sampler2D last;
uniform sampler2D depthPicture;
uniform mat4 toWorld;
uniform mat4 toLast;
uniform vec3 moved;
uniform float smoothing;
void main()
{
    ivec2 pixel = ivec2(gl_FragCoord.xy);
    ivec2 end = textureSize(fresh, 0) - 1;
    vec4 color = texelFetch(fresh, pixel, 0);
    vec4 sum = vec4(0.0);
    vec4 squares = vec4(0.0);
    for (int x = -1; x <= 1; x++)
        for (int y = -1; y <= 1; y++)
        {
            vec4 other = texelFetch(fresh, clamp(pixel + ivec2(x, y), ivec2(0), end), 0);
            sum += other;
            squares += other * other;
        }
    vec4 middle = sum / 9.0;
    vec4 range = sqrt(max(squares / 9.0 - middle * middle, 0.0)) * 1.5 + 0.002;

    float depth = texture(depthPicture, place).r;
    vec4 world = toWorld * vec4(vec3(place, depth) * 2.0 - 1.0, 1.0);
    vec3 offset = world.xyz / world.w;
    // the sky does not come closer
    vec4 before = toLast * vec4(depth < 1.0 ? offset + moved : offset, 1.0);
    vec2 old = before.xy / before.w * 0.5 + 0.5;
    if (before.w <= 0.0 || any(lessThan(old, vec2(0.0))) || any(greaterThan(old, vec2(1.0))))
    {
        FragColor = color;
        return;
    }
    vec4 history = clamp(texture(last, old), middle - range, middle + range);
    FragColor = mix(color, history, smoothing);
}";

/// Puts the small picture on the big one, without colors that cross the edges of objects.
const PUT: &str = "#version 330 core
in vec2 place;
out vec4 FragColor;
uniform sampler2D effect;
uniform sampler2D depthPicture;
uniform float lineA;
uniform float lineB;
uniform bool sky;
float away(float depth)
{
    return depth >= 1.0 ? 1e9 : lineB / (depth * 2.0 - 1.0 + lineA);
}
void main()
{
    float own = sky ? 1e9 : away(texture(depthPicture, place).r);
    vec2 size = vec2(textureSize(effect, 0));
    vec2 at = place * size;
    ivec2 pixel = ivec2(at);
    vec4 sum = vec4(0.0);
    float parts = 0.0;
    for (int x = -1; x <= 1; x++)
        for (int y = -1; y <= 1; y++)
        {
            ivec2 other = clamp(pixel + ivec2(x, y), ivec2(0), ivec2(size) - 1);
            vec2 center = vec2(other) + 0.5;
            vec2 near = max(1.0 - abs(center - at), 0.0);
            float distance = away(texture(depthPicture, center / size).r);
            float same = exp(-abs(distance - own) / max(own, 0.001) * 30.0);
            float part = (near.x * near.y + 0.0005) * (same + 0.00001);
            sum += texelFetch(effect, other, 0) * part;
            parts += part;
        }
    FragColor = sum / parts;
}";

/// Pictures that nobody used for so many draws are deleted.
pub(super) const MOST_IDLE: u32 = 60;

/// The pictures of one effect.
struct Layer {
    fresh: FrameBuffer,
    /// The smooth picture and the one before. None without smoothing.
    smooth: Option<[FrameBuffer; 2]>,
}

impl Layer {
    fn new((width, height): (u32, u32), smooth: bool) -> Result<Self, EngineError> {
        // its colors are already multiplied by the alpha
        let picture = || FrameBuffer::only_color(width, height, TextureFormat::Rgba16F);
        let smooth = smooth.then(|| Ok::<_, EngineError>([picture()?, picture()?])).transpose()?;
        Ok(Self { fresh: picture()?, smooth })
    }

    fn fits(&self, size: (u32, u32), smooth: bool) -> bool {
        self.fresh.fits(size, 0, TextureFormat::Rgba16F) && self.smooth.is_some() == smooth
    }
}

/// Where a camera was in the last picture.
#[derive(Clone, Copy)]
struct Past {
    matrix: Mat4,
    eye: Vec3,
}

/// Everything for the pictures of one size.
struct View {
    depth: DepthCopy,
    layers: HashMap<EngineObject, Layer>,
    past: Option<Past>,
    frame: i32,
    idle: u32,
}

struct Tools {
    smooth: Shader,
    put: Shader,
    /// OpenGL needs one, also when it is empty.
    vao: VertexArray,
}

#[derive(Default)]
pub(super) struct ScreenEffects {
    tools: Option<Tools>,
    views: HashMap<(u32, u32), View>,
    /// The graphics card could not do it, so it is not tried in every frame.
    failed: bool,
}

fn bind(texture: &Texture, shader: &Shader, name: &str, slot: u32) {
    texture.bind(slot);
    shader.uniforms().set_int(name, slot as i32);
}

/// The effects that this camera shows, the first one is drawn first.
fn shown(scene: &Scene) -> Vec<(EngineObject, ScreenEffect)> {
    let is_shown = |object| {
        scene.is_active(object)
            && scene.is_component_active(object, TypeId::of::<ScreenEffect>())
            && scene.is_seen_by(object, &scene.camera)
            && scene.get_component::<Material>(object).is_some()
    };
    let effects = scene.components_of::<ScreenEffect>().map(|(object, effect)| (object, *effect));
    let mut effects: Vec<_> = effects.filter(|(object, _)| is_shown(*object)).collect();
    effects.sort_by_key(|(_, effect)| effect.order);
    effects
}

impl Tools {
    fn new() -> Result<Self, EngineError> {
        Ok(Self {
            smooth: Shader::from_source("Smooth", VERTEX, SMOOTH)?,
            put: Shader::from_source("Put", VERTEX, PUT)?,
            vao: VertexArray::default(),
        })
    }

    fn draw(&self) {
        self.vao.draw_arrays(gl::TRIANGLES, 3);
    }
}

impl View {
    fn new(size: (u32, u32)) -> Result<Self, EngineError> {
        let depth = DepthCopy::new(size)?;
        Ok(Self { depth, layers: HashMap::new(), past: None, frame: 0, idle: 0 })
    }
}

impl ScreenEffects {
    /// Works on the frame buffer that is in use.
    pub fn draw(
        &mut self,
        scene: &Scene,
        globals: &ShaderGlobalContext,
        ctx: &EngineContext,
        counts: &mut DrawCounts,
    ) {
        if self.failed || !scene.has_any::<ScreenEffect>() {
            return;
        }
        let effects = shown(scene);
        let (mut target, mut area) = (0, [0; 4]);
        unsafe {
            gl::GetIntegerv(gl::DRAW_FRAMEBUFFER_BINDING, &mut target);
            gl::GetIntegerv(gl::VIEWPORT, area.as_mut_ptr());
        }
        // the depth of the window can not be read
        if effects.is_empty() || target == 0 {
            return;
        }
        unsafe {
            gl::Disable(gl::DEPTH_TEST);
            gl::DepthMask(gl::FALSE);
        }
        let result = self.draw_all(&effects, scene, globals, ctx, (target as u32, area));
        unsafe {
            gl::BindFramebuffer(gl::FRAMEBUFFER, target as u32);
            gl::Viewport(area[0], area[1], area[2], area[3]);
            gl::DepthFunc(gl::LESS);
            gl::Disable(gl::BLEND);
            gl::DepthMask(gl::TRUE);
            gl::Enable(gl::DEPTH_TEST);
        }
        counts.draw_calls += effects.len();
        if let Err(e) = result {
            report!(Error, "[ScreenEffect] {e}");
            self.failed = true;
        }
    }

    fn draw_all(
        &mut self,
        effects: &[(EngineObject, ScreenEffect)],
        scene: &Scene,
        globals: &ShaderGlobalContext,
        ctx: &EngineContext,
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
        view.frame = (view.frame + 1) % 4096;
        view.layers.retain(|object, _| effects.iter().any(|(other, _)| other == object));
        view.depth.take(target);

        // without the place of the camera, so the numbers stay exact far away from the center
        let mut turned = globals.view;
        turned.w_axis = Mat4::IDENTITY.w_axis;
        let matrix = globals.projection * turned;
        let now = Past { matrix, eye: globals.view_pos };
        let past = view.past.replace(now);
        let to_world = matrix.inverse();
        for (object, effect) in effects {
            let Some(material) = scene.get_component::<Material>(*object) else { continue };
            let small = effect.picture_size(size);
            let smoothing = effect.smoothing();
            let is_new = !view.layers.get(object).is_some_and(|l| l.fits(small, smoothing > 0.0));
            if is_new {
                view.layers.remove(object);
                view.layers.insert(*object, Layer::new(small, smoothing > 0.0)?);
            }
            let Some(layer) = view.layers.get_mut(object) else { continue };

            let shader = material.shader();
            shader.bind();
            let uniforms = shader.uniforms();
            view.depth.bind(0);
            let mut slot = 1;
            if uniforms.has_uniform("_Depth") {
                uniforms.set_int("_Depth", 0);
            }
            if uniforms.has_uniform("_ToWorld") {
                uniforms.set_mat4("_ToWorld", &to_world);
            }
            if uniforms.has_uniform("_Frame") {
                // noise that changes needs the smoothing
                uniforms.set_int("_Frame", if smoothing > 0.0 { view.frame } else { 0 });
            }
            ctx.globals.upload(uniforms, &mut slot);
            globals.upload_globals(uniforms);
            material.upload(uniforms, slot, ctx);
            unsafe {
                gl::Enable(gl::BLEND);
                gl::BlendFuncSeparate(gl::SRC_ALPHA, gl::ZERO, gl::ONE, gl::ZERO);
            }
            layer.fresh.fill(|| tools.draw());
            unsafe { gl::Disable(gl::BLEND) }

            if let Some([smooth, last]) = &mut layer.smooth {
                std::mem::swap(smooth, last);
                let shader = &tools.smooth;
                shader.bind();
                bind(layer.fresh.color(), shader, "fresh", 0);
                bind(last.color(), shader, "last", 1);
                view.depth.bind(2);
                let uniforms = shader.uniforms();
                uniforms.set_int("depthPicture", 2);
                uniforms.set_float("depth", 0.0);
                uniforms.set_mat4("toWorld", &to_world);
                let past = past.filter(|_| !is_new);
                uniforms.set_float("smoothing", if past.is_some() { smoothing } else { 0.0 });
                let past = past.unwrap_or(now);
                uniforms.set_mat4("toLast", &past.matrix);
                uniforms.set_vec3("moved", now.eye - past.eye);
                smooth.fill(|| tools.draw());
            }
            let picture = layer.smooth.as_ref().map_or(&layer.fresh, |[smooth, _]| smooth);
            put(tools, picture.color(), &view.depth, &globals.projection, (target, area));
        }
        Ok(())
    }
}

/// Mixes the picture of an effect into the target. The edges of objects are smooth when the target
/// has several depths for a pixel, so the sky and the objects are done separately.
fn put(
    tools: &Tools,
    effect: &Texture,
    depth: &DepthCopy,
    projection: &Mat4,
    (target, area): (u32, [i32; 4]),
) {
    let shader = &tools.put;
    unsafe {
        gl::BindFramebuffer(gl::FRAMEBUFFER, target);
        gl::Viewport(area[0], area[1], area[2], area[3]);
        gl::Enable(gl::BLEND);
        gl::BlendFuncSeparate(gl::ONE, gl::ONE_MINUS_SRC_ALPHA, gl::ZERO, gl::ONE);
        gl::Enable(gl::DEPTH_TEST);
    }
    shader.bind();
    bind(effect, shader, "effect", 0);
    depth.bind(1);
    let uniforms = shader.uniforms();
    uniforms.set_int("depthPicture", 1);
    let line = distance_line(projection);
    uniforms.set_float("lineA", line.x);
    uniforms.set_float("lineB", line.y);
    for (sky, compare) in [(true, gl::LEQUAL), (false, gl::GREATER)] {
        unsafe { gl::DepthFunc(compare) }
        uniforms.set_bool("sky", sky);
        uniforms.set_float("depth", 1.0);
        tools.draw();
    }
    unsafe { gl::Disable(gl::DEPTH_TEST) }
}

/// The distance is `y / (depth + x)`, with a depth from -1 to 1. An orthographic picture has another
/// formula, but there it only has to be different for different depths.
pub(super) fn distance_line(projection: &Mat4) -> Vec2 {
    if projection.z_axis.w == 0.0 {
        return Vec2::new(-1.5, -1.0);
    }
    Vec2::new(projection.z_axis.z, projection.w_axis.z)
}

#[cfg(test)]
mod tests {
    use glam::Vec4;
    use glam::camera::rh::proj::opengl;

    use super::*;

    #[test]
    fn the_distance_comes_from_the_depth() {
        let projection = opengl::perspective(1.0, 1.5, 0.5, 5000.0);
        let line = distance_line(&projection);
        for distance in [0.5, 3.0, 800.0] {
            let place: Vec4 = projection * Vec4::new(0.0, 0.0, -distance, 1.0);
            let found = line.y / (place.z / place.w + line.x);
            assert!((found - distance).abs() < distance * 0.02, "{found} is not {distance}");
        }
    }
}

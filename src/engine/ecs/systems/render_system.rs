use std::any::TypeId;
use std::time::Instant;

use super::SystemBase;
use super::ambient_occlusion::AmbientOcclusion;
use super::draw_list::{Batch, DrawList, Eye};
use super::lamp_list::LampList;
use super::probe_list::ProbeList;
use super::screen_effects::ScreenEffects;
use super::sun_view::{LightView, SunView};
use crate::EngineContext;
use crate::camera::Frustum;
use crate::component::{Material, Mesh, MeshRender};
use crate::ecs::Scene;
use crate::ecs::manager::{ComponentEvent, ComponentListener, EngineObject};
use crate::profiler::{DrawCounts, Section};
use crate::render::{CASCADES, MeshCache, ShadowKind, ShadowMap, VertexBuffer};
use crate::shader::{Blend, Program, Shader, ShaderGlobalContext};

/// Only the shape, for the shadows.
const SHADOW_VERTEX: &str = "#version 330 core
layout(location = 0) in vec3 aPos;
uniform mat4 model;
uniform mat4 view;
uniform mat4 projection;
void main() { gl_Position = projection * view * model * vec4(aPos, 1.0); }";
const SHADOW_FRAGMENT: &str = "#version 330 core
void main() {}";

/// Shows a picture of the whole view, through the shape of the mesh.
const PORTAL_VERTEX: &str = "#version 330 core
layout(location = 0) in vec3 aPos;
uniform mat4 model;
uniform mat4 view;
uniform mat4 projection;
out vec4 corner;
void main()
{
    corner = projection * view * model * vec4(aPos, 1.0);
    gl_Position = projection * view * model * vec4(aPos, 1.0);
}";
const PORTAL_FRAGMENT: &str = "#version 330 core
in vec4 corner;
uniform sampler2D picture;
out vec4 FragColor;
void main()
{
    FragColor = vec4(texture(picture, corner.xy / corner.w * 0.5 + 0.5).rgb, 1.0);
}";

/// The map of one kind of light. It is made for the first shadow, and again for another quality.
#[derive(Default)]
struct MapPlace {
    map: Option<ShadowMap>,
    /// What the graphics card could not make, so it is not tried in every frame.
    failed: Option<(u32, usize)>,
}

impl MapPlace {
    /// Put it back into `map` after drawing. None when there is no place for it.
    fn take(&mut self, kind: ShadowKind, size: u32, layers: usize) -> Option<ShadowMap> {
        if self.failed == Some((size, layers)) {
            return None;
        }
        let fits = |map: &ShadowMap| map.size() == size && map.layers() >= layers;
        if !self.map.as_ref().is_some_and(fits) {
            // the old one first, two big ones may not fit in the memory
            self.map = None;
            match ShadowMap::new(kind, size, layers) {
                Ok(map) => self.map = Some(map),
                Err(e) => {
                    report!(Error, "[Shadow] {e}");
                    self.failed = Some((size, layers));
                }
            }
        }
        self.map.take()
    }
}

/// What every step of one picture needs.
struct Frame<'a> {
    scene: &'a Scene,
    globals: &'a ShaderGlobalContext,
    eye: &'a Eye,
    ctx: &'a EngineContext,
}

/// Draws every object that has a MeshRender, a Mesh and a Material.
#[derive(Default)]
pub struct RenderSystem {
    list: DrawList,
    /// Objects that got a MeshRender since the last picture.
    added: Vec<EngineObject>,
    meshes: MeshCache,
    /// The world matrices of this frame. It is made when there is a window.
    models: Option<VertexBuffer>,
    /// None inside when it failed.
    shape_shader: Option<Option<Shader>>,
    portal_shader: Option<Option<Shader>>,
    sun_map: MapPlace,
    spot_map: MapPlace,
    lamps: LampList,
    probes: ProbeList,
    ambient_occlusion: AmbientOcclusion,
    screen_effects: ScreenEffects,
}

pub(super) fn begin_blend(blend: Blend) {
    let target = match blend {
        Blend::Opaque => return,
        Blend::Alpha => gl::ONE_MINUS_SRC_ALPHA,
        Blend::Add => gl::ONE,
    };
    unsafe {
        gl::Enable(gl::BLEND);
        // the picture itself stays solid, or the editor shows through it
        gl::BlendFuncSeparate(gl::SRC_ALPHA, target, gl::ZERO, gl::ONE);
        // it must not hide the see-through objects behind it
        gl::DepthMask(gl::FALSE);
    }
}

pub(super) fn end_blend() {
    unsafe {
        gl::DepthMask(gl::TRUE);
        gl::Disable(gl::BLEND);
    }
}

fn viewport_height() -> f32 {
    let mut viewport = [0; 4];
    unsafe { gl::GetIntegerv(gl::VIEWPORT, viewport.as_mut_ptr()) }
    viewport[3] as f32
}

impl RenderSystem {
    fn draw(
        &mut self,
        batches: &[Batch],
        scene: &Scene,
        globals: &ShaderGlobalContext,
        sun: Option<&SunView>,
        ctx: &EngineContext,
        counts: &mut DrawCounts,
    ) {
        let buffer = upload_models(&mut self.models, batches);

        let mut first = 0;
        // the program that has the values of this frame, and the texture slots they use
        let mut ready = None;
        for batch in batches {
            let start = first;
            let count = batch.models.len();
            first += count;
            let Some(material) = scene.get_component::<Material>(batch.object) else { continue };
            let Some(mesh) = scene.get_component::<Mesh>(batch.object) else { continue };
            let mesh = self.meshes.get(mesh, batch.level);
            if let Some(picture) = scene.portal_pictures.get(&batch.object)
                && let Some(program) = portal_program(&mut self.portal_shader)
            {
                program.bind();
                globals.upload_globals(program.uniforms());
                picture.bind(0);
                program.uniforms().set_int("picture", 0);
                mesh.vao.set_models(buffer, start);
                mesh.vao.draw_instances(mesh.index_count, count);
                ready = None;
                counts.draw_calls += 1;
                counts.objects += count;
                counts.triangles += mesh.index_count / 3 * count;
                continue;
            }
            let shader = material.shader();
            let blend = shader.blend();
            let instanced = shader.instanced();
            let program = instanced.unwrap_or(shader.program());
            let slot = match ready {
                Some((id, slot)) if id == program.id() => slot,
                _ => {
                    program.bind();
                    let mut slot = 0;
                    ctx.globals.upload(program.uniforms(), &mut slot);
                    globals.upload_globals(program.uniforms());
                    match sun {
                        Some(sun) => sun.upload(program.uniforms()),
                        None => SunView::switch_off(program.uniforms()),
                    }
                    self.lamps.upload(program.uniforms());
                    self.probes.upload(program.uniforms());
                    ready = Some((program.id(), slot));
                    slot
                }
            };
            material.upload(program.uniforms(), slot, ctx);
            begin_blend(blend);
            if instanced.is_some() {
                mesh.vao.set_models(buffer, start);
                mesh.vao.draw_instances(mesh.index_count, count);
                counts.draw_calls += 1;
            } else {
                for model in &batch.models {
                    if program.uniforms().has_uniform("model") {
                        program.uniforms().set_mat4("model", model);
                    }
                    mesh.vao.draw_elements(mesh.index_count);
                }
                counts.draw_calls += count;
            }
            if blend != Blend::Opaque {
                end_blend();
            }
            counts.objects += count;
            counts.triangles += mesh.index_count / 3 * count;
            if batch.level > 0 {
                counts.simpler += count;
            }
        }
    }
}

impl RenderSystem {
    /// Draws the shapes as the sun sees them. None when it has no shadows.
    fn draw_sun_shadows(&mut self, frame: &Frame, counts: &mut DrawCounts) -> Option<SunView> {
        let graphics = &frame.ctx.graphics;
        let size = graphics.shadow_size();
        let light = &frame.scene.light;
        let wanted = size > 0 && light.enabled && light.shadow_strength > 0.0;
        if !wanted || self.list.len() == 0 {
            return None;
        }
        let camera = (&frame.globals.view, &frame.globals.projection);
        let distance = graphics.shadow_distance();
        let sun = SunView::new(light.source(), light.shadow_strength, camera, distance, size)?;
        let map = self.sun_map.take(ShadowKind::Sun, size, CASCADES)?;
        map.render(CASCADES, |index| {
            let view = &sun.cascades[index];
            let frustum = Frustum::new(view.projection * view.view).without_near();
            self.draw_casters(frame, view, &frustum, counts);
        });
        map.bind();
        self.sun_map.map = Some(map);
        Some(sun)
    }

    fn draw_spot_shadows(&mut self, frame: &Frame, counts: &mut DrawCounts) {
        let views = self.lamps.views.clone();
        if views.is_empty() {
            return;
        }
        let size = frame.ctx.graphics.spot_shadow_size();
        // not a new map for every spot that comes into the picture
        let layers = views.len().next_power_of_two();
        let Some(map) = self.spot_map.take(ShadowKind::Spot, size, layers) else {
            self.lamps.remove_shadows();
            return;
        };
        map.render(views.len(), |index| {
            let view = &views[index];
            let frustum = Frustum::new(view.projection * view.view);
            self.draw_casters(frame, view, &frustum, counts);
        });
        map.bind();
        self.spot_map.map = Some(map);
    }

    /// Draws what throws a shadow into the picture of a light.
    fn draw_casters(
        &mut self,
        frame: &Frame,
        view: &LightView,
        frustum: &Frustum,
        counts: &mut DrawCounts,
    ) {
        let casters = self.list.casters(frustum, frame.eye);
        self.draw_shapes(&casters.plain, frame.scene, view, counts);
        if casters.special.is_empty() {
            return;
        }
        let globals = ShaderGlobalContext {
            view: view.view,
            projection: view.projection,
            drawn_projection: view.projection,
            ..*frame.globals
        };
        self.draw(&casters.special, frame.scene, &globals, None, frame.ctx, counts);
    }

    fn draw_shapes(
        &mut self,
        batches: &[Batch],
        scene: &Scene,
        view: &LightView,
        counts: &mut DrawCounts,
    ) {
        let shader = self.shape_shader.get_or_insert_with(|| {
            Shader::from_source("Shadow", SHADOW_VERTEX, SHADOW_FRAGMENT)
                .inspect_err(|e| report!(Error, "[Shadow] {e}"))
                .ok()
        });
        let Some(program) = shader.as_ref().and_then(Shader::instanced) else { return };
        let buffer = upload_models(&mut self.models, batches);
        program.bind();
        program.uniforms().set_mat4("view", &view.view);
        program.uniforms().set_mat4("projection", &view.projection);
        let mut first = 0;
        for batch in batches {
            let start = first;
            first += batch.models.len();
            let Some(mesh) = scene.get_component::<Mesh>(batch.object) else { continue };
            let mesh = self.meshes.get(mesh, batch.level);
            mesh.vao.set_models(buffer, start);
            mesh.vao.draw_instances(mesh.index_count, batch.models.len());
            counts.draw_calls += 1;
            counts.triangles += mesh.index_count / 3 * batch.models.len();
        }
    }
}

/// None when the graphics card can not make it.
fn portal_program(shader: &mut Option<Option<Shader>>) -> Option<&Program> {
    let shader = shader.get_or_insert_with(|| {
        Shader::from_source("Portal", PORTAL_VERTEX, PORTAL_FRAGMENT)
            .inspect_err(|e| report!(Error, "[Portal] {e}"))
            .ok()
    });
    shader.as_ref().and_then(Shader::instanced)
}

/// The world matrices of all batches, one after the other.
fn upload_models<'a>(buffer: &'a mut Option<VertexBuffer>, batches: &[Batch]) -> &'a VertexBuffer {
    let models: Vec<_> = batches.iter().flat_map(|batch| &batch.models).copied().collect();
    let buffer = buffer.get_or_insert_default();
    buffer.upload(&models, gl::STREAM_DRAW);
    buffer
}

impl SystemBase for RenderSystem {
    fn render(&mut self, scene: &mut Scene, ctx: &mut EngineContext) {
        let started = Instant::now();
        let globals = scene.shader_globals(ctx);
        let eye = Eye {
            position: globals.view_pos,
            flat_front: scene.camera.is_orthographic().then(|| scene.camera.front()),
            view_projection: globals.projection * globals.view,
            pixels: globals.projection.y_axis.y * viewport_height() / 2.0,
            detail_error: scene.detail_error,
            layers: scene.camera.output.layers,
            hidden: scene.camera.hidden,
        };
        let frustum = Frustum::new(eye.view_projection);
        self.lamps.update(scene, &frustum, eye.position, ctx.graphics.spot_shadow_size());
        self.probes.update(scene, eye.position);
        self.meshes.remove_unused();
        self.list.update(scene, std::mem::take(&mut self.added));
        let mut shadow_counts = DrawCounts::default();
        let frame = Frame { scene, globals: &globals, eye: &eye, ctx };
        let sun = self.draw_sun_shadows(&frame, &mut shadow_counts);
        self.draw_spot_shadows(&frame, &mut shadow_counts);
        self.probes.bind();
        let batches = self.list.visible(&eye);
        let mut counts = DrawCounts::default();
        let is_solid = |batch: &Batch| {
            let material = scene.get_component::<Material>(batch.object);
            material.is_none_or(|material| material.shader().blend() == Blend::Opaque)
        };
        // the see-through ones are at the end
        let (solid, blended) = batches.split_at(batches.partition_point(is_solid));
        self.draw(solid, scene, &globals, sun.as_ref(), ctx, &mut counts);
        self.ambient_occlusion.draw(scene, &globals, ctx.graphics.ambient_occlusion);
        self.screen_effects.draw(scene, &globals, ctx, &mut counts);
        self.draw(blended, scene, &globals, sun.as_ref(), ctx, &mut counts);
        counts.hidden = self.list.len() - counts.objects;
        // the objects are the ones that the camera sees
        counts.draw_calls += shadow_counts.draw_calls;
        counts.triangles += shadow_counts.triangles;
        ctx.profiler.add_counts(counts);
        ctx.profiler.add(Section::Drawing, started);
    }
}

impl ComponentListener for RenderSystem {
    fn on_component_added(&mut self, event: ComponentEvent) {
        if event.type_id == TypeId::of::<MeshRender>() {
            self.added.push(event.object);
        }
    }
}

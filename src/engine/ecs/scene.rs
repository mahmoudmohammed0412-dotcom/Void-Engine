use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::rc::Rc;

use glam::Vec3;

use super::Background;
use super::main_objects::MainObjects;
use super::manager::{Change, ComponentManager, EngineObject, EngineObjectManager};
use super::systems::{
    AudioUpdates, BehaviourSystem, EffectUpdates, ParticleUpdates, PhysicsSystem, RenderSystem,
    SpriteSystem, SystemBase, TransformSystem,
};
use crate::EngineContext;
use crate::camera::{Camera, CameraOutput, ECamera};
use crate::component::{Component, MeshRender, Parent, Transform};
use crate::light::{GlobalLight, Light};
use crate::particle::ParticleSystem;
use crate::physics::{Collider, Collider2D, PhysicsWorld, PhysicsWorld2D, Rigidbody, Rigidbody2D};
use crate::render::Effects;
use crate::render::clear_color;
use crate::shader::ShaderGlobalContext;
use crate::skybox::SkyBox;
use crate::texture::Texture;
use crate::vfx::{EffectLook, EffectPart, EffectPlayer};
use crate::view::{Portal, ProbeLight};

/// Owns the objects, their components and the systems that run them.
pub struct Scene {
    /// What the main camera sees. A change also moves its object, see `main_camera`.
    pub camera: ECamera,
    /// The sun. A change also moves its object, see `sun`.
    pub light: Light,
    pub global_light: GlobalLight,
    pub background: Background,
    /// The sky of this scene: a folder of the assets with six pictures, such as `Skies/Night/`, or
    /// one picture, such as `Skies/Sunset.jpg`. The folder `skybox` when it is empty.
    pub sky: String,
    pub effects: Effects,
    pub physics: PhysicsWorld,
    /// Its objects never touch the ones in `physics`.
    pub physics_2d: PhysicsWorld2D,
    pub(super) main: MainObjects,
    objects: EngineObjectManager,
    components: ComponentManager,
    systems: Vec<Box<dyn SystemBase>>,
    skybox: Option<SkyBox>,
    /// How many pixels a far object may look different when it is drawn with a simpler model.
    /// 0 always draws the full models.
    pub detail_error: f32,
    playing: bool,
    /// The effect of this object starts again and again while the scene does not play.
    pub preview: Option<EngineObject>,
    /// The buttons that were clicked in the last frame.
    clicks: Vec<EngineObject>,
    selected_button: Option<EngineObject>,
    /// What the camera sees in the portals. Only while it draws.
    pub(crate) portal_pictures: HashMap<EngineObject, Rc<Texture>>,
    /// The finished pictures of the reflection probes.
    pub(crate) probes: Vec<ProbeLight>,
}

type RunSystem = fn(&mut dyn SystemBase, &mut Scene, &mut EngineContext);

impl Scene {
    pub fn new(ctx: &mut EngineContext) -> Self {
        let mut scene = Self::empty(ctx.aspect_ratio());
        // a scene without its skybox still works
        scene.skybox = SkyBox::new().inspect_err(|e| report!(Error, "{e}")).ok();
        scene
    }

    /// Without a window, so it can not be drawn.
    #[doc(hidden)]
    pub fn for_tests() -> Self {
        Self::empty(1.0)
    }

    pub(crate) fn empty(aspect: f32) -> Self {
        let mut camera = ECamera::new(aspect);
        camera.transform.position.z = -5.0;
        let mut scene = Self {
            camera,
            light: Light::new(Vec3::new(0.0, 5.0, 3.0), Vec3::ONE, 5.0),
            global_light: GlobalLight::default(),
            background: Background::default(),
            sky: String::new(),
            effects: Effects::default(),
            physics: PhysicsWorld::default(),
            physics_2d: PhysicsWorld2D::default(),
            main: MainObjects::default(),
            objects: EngineObjectManager::default(),
            components: ComponentManager::default(),
            systems: Vec::new(),
            skybox: None,
            detail_error: 1.0,
            playing: true,
            preview: None,
            clicks: Vec::new(),
            selected_button: None,
            portal_pictures: HashMap::new(),
            probes: Vec::new(),
        };
        scene.add_system(BehaviourSystem::default());
        scene.add_system(PhysicsSystem);
        scene.add_system(TransformSystem);
        scene.add_system(EffectUpdates::default());
        scene.add_system(ParticleUpdates);
        scene.add_system(AudioUpdates);
        scene.add_system(RenderSystem::default());
        scene.add_system(SpriteSystem::default());
        scene
    }

    // objects

    /// Panics when the name is already used: objects are found by name.
    pub fn create_engine_object(&mut self, name: &str) -> EngineObject {
        assert!(self.objects.find(name).is_none(), "EngineObject with name {name} already exists");
        let object = self.objects.create_engine_object(name);
        self.components.add(object, Transform::default());
        object
    }

    /// Also destroys the children.
    pub fn destroy_engine_object(&mut self, object: EngineObject) {
        if !self.contains(object) {
            return;
        }
        for child in self.children(object) {
            self.destroy_engine_object(child);
        }
        TransformSystem::detach(&mut self.components, object);
        self.components.remove_all(object);
        self.objects.destroy_engine_object(object);
    }

    pub fn find_engine_object(&self, name: &str) -> Option<EngineObject> {
        self.objects.find(name)
    }

    pub fn contains(&self, object: EngineObject) -> bool {
        self.objects.contains(object)
    }

    pub fn name(&self, object: EngineObject) -> &str {
        self.objects.name(object)
    }

    /// False when the name is empty or already used by another object.
    pub fn rename(&mut self, object: EngineObject, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() || self.objects.find(name).is_some_and(|other| other != object) {
            return false;
        }
        let old = self.objects.name(object).to_string();
        self.objects.rename(object, name);
        // they know the other side by its name
        let leads_here = |(_, portal): &(EngineObject, &Portal)| portal.exit == old;
        let portals: Vec<_> =
            self.components_of::<Portal>().filter(leads_here).map(|(portal, _)| portal).collect();
        for portal in portals {
            if let Some(portal) = self.get_component_mut::<Portal>(portal) {
                portal.exit = name.to_string();
            }
        }
        true
    }

    /// `Cube`, then `Cube (1)`, `Cube (2)`...
    pub fn unique_name(&self, name: &str) -> String {
        self.objects.unique_name(name)
    }

    pub fn is_active(&self, object: EngineObject) -> bool {
        self.objects.is_active(object)
    }

    pub fn set_active(&mut self, object: EngineObject, active: bool) {
        self.objects.set_active(object, active);
        // it is not drawn any more, or again
        self.components.mark_changed(object, TypeId::of::<MeshRender>());
    }

    pub fn layer(&self, object: EngineObject) -> u8 {
        self.objects.layer(object)
    }

    /// Cameras choose which layers they see. They go from 0 to 15.
    pub fn set_layer(&mut self, object: EngineObject, layer: u8) {
        self.objects.set_layer(object, layer.min(CameraOutput::LAYERS - 1));
        self.components.mark_changed(object, TypeId::of::<MeshRender>());
    }

    /// Also changes everything below the object.
    pub fn set_layer_of_all(&mut self, object: EngineObject, layer: u8) {
        self.set_layer(object, layer);
        for child in self.children(object) {
            self.set_layer_of_all(child, layer);
        }
    }

    /// Only asks for the layer, not for the place.
    pub(crate) fn is_seen_by(&self, object: EngineObject, camera: &ECamera) -> bool {
        camera.output.sees_layer(self.layer(object)) && camera.hidden != Some(object)
    }

    /// Every object, in the order they were created.
    pub fn objects(&self) -> Vec<EngineObject> {
        self.objects.iter().collect()
    }

    /// The objects without a parent object.
    pub fn root_objects(&self) -> Vec<EngineObject> {
        self.roots().map(|(object, _)| object).collect()
    }

    /// Without a search for each transform, so it is fast in big scenes.
    pub fn roots(&self) -> impl Iterator<Item = (EngineObject, &Transform)> {
        let transforms = self.components.all_of_type::<Transform>();
        transforms.filter(|(_, t)| !matches!(t.parent(), Some(Parent::Object(_))))
    }

    pub fn children(&self, object: EngineObject) -> Vec<EngineObject> {
        self.get_component::<Transform>(object).map_or(Vec::new(), |t| t.children().to_vec())
    }

    // components

    /// Replaces the component of the same type, if there is one.
    pub fn add_component<T: Component>(&mut self, object: EngineObject, component: T) {
        if !self.contains(object) {
            report!(Error, "[Scene] can not add {} to a destroyed object", component.name());
            return;
        }
        self.components.add(object, component);
    }

    pub fn get_component<T: Component>(&self, object: EngineObject) -> Option<&T> {
        self.components.get(object)
    }

    pub fn get_component_mut<T: Component>(&mut self, object: EngineObject) -> Option<&mut T> {
        self.components.get_mut(object)
    }

    pub fn remove_component<T: Component>(&mut self, object: EngineObject) {
        self.components.remove(object, TypeId::of::<T>());
    }

    pub fn set_component_active<T: Component>(&mut self, object: EngineObject, active: bool) {
        self.components.set_active(object, TypeId::of::<T>(), active);
    }

    /// Panics when the object was destroyed: every living object has a transform.
    pub fn transform(&self, object: EngineObject) -> &Transform {
        self.get_component(object).expect("the object was destroyed")
    }

    pub fn transform_mut(&mut self, object: EngineObject) -> &mut Transform {
        self.get_component_mut(object).expect("the object was destroyed")
    }

    /// Every object with this component, in the order they were created.
    pub fn components_of<T: Component>(&self) -> impl Iterator<Item = (EngineObject, &T)> {
        self.components.all_of_type()
    }

    pub(crate) fn has_any<T: Component>(&self) -> bool {
        self.components.has_any::<T>()
    }

    /// How an effect shows the object right now.
    pub(crate) fn effect_look(&self, object: EngineObject) -> EffectLook {
        if !self.has_any::<EffectPart>() {
            return EffectLook::default();
        }
        self.get_component::<EffectPart>(object).map_or(EffectLook::default(), |p| p.live.look)
    }

    pub(crate) fn components(&self) -> &ComponentManager {
        &self.components
    }

    pub(crate) fn components_mut(&mut self) -> &mut ComponentManager {
        &mut self.components
    }

    // for tools that only know the type while running, like the inspector

    pub fn component_types(&self, object: EngineObject) -> Vec<TypeId> {
        self.components.types_of(object)
    }

    /// The names of the components and the Rust scripts of an object.
    pub fn component_names(&self, object: EngineObject) -> Vec<&'static str> {
        self.components.names_of(object)
    }

    pub fn component_dyn_mut(
        &mut self,
        object: EngineObject,
        type_id: TypeId,
    ) -> Option<&mut dyn Component> {
        self.components.get_dyn_mut(object, type_id)
    }

    pub fn remove_component_by_type(&mut self, object: EngineObject, type_id: TypeId) {
        self.components.remove(object, type_id);
    }

    pub fn is_component_active(&self, object: EngineObject, type_id: TypeId) -> bool {
        self.components.is_active(object, type_id)
    }

    pub fn set_component_active_by_type(
        &mut self,
        object: EngineObject,
        type_id: TypeId,
        active: bool,
    ) {
        self.components.set_active(object, type_id, active);
    }

    // hierarchy

    /// The object stays where it is in the world. None makes it a root object.
    pub fn set_parent(&mut self, child: EngineObject, parent: Option<EngineObject>) {
        let light = self.light.transform.local_matrix();
        let parent = parent.map(Parent::Object);
        TransformSystem::set_parent(&mut self.components, &light, child, parent);
    }

    /// Puts the object at another place among the children of its parent. 0 is the first one.
    pub fn set_child_index(&mut self, child: EngineObject, index: usize) {
        let Some(Parent::Object(parent)) = self.transform(child).parent() else { return };
        let Some(parent) = self.get_component_mut::<Transform>(parent) else { return };
        parent.children.retain(|other| *other != child);
        parent.children.insert(index.min(parent.children.len()), child);
    }

    /// The object follows the scene light. Its position becomes relative to the light.
    pub fn attach_to_light(&mut self, child: EngineObject) {
        if let Some(sun) = self.sun() {
            self.attach_below(child, sun);
            return;
        }
        TransformSystem::detach(&mut self.components, child);
        if let Some(transform) = self.get_component_mut::<Transform>(child) {
            transform.parent = Some(Parent::Light);
        }
    }

    pub fn update_transforms(&mut self) {
        let light = self.light.transform.local_matrix();
        TransformSystem::update_all(&mut self.components, &light);
    }

    /// Puts the objects where physics moved them.
    /// `update` does it, this is only for measuring.
    #[doc(hidden)]
    pub fn update_physics(&mut self, delta: f32) {
        if !self.playing {
            self.physics.clear();
            self.physics_2d.clear();
            return;
        }
        let parts = &self.components;
        // the last object with physics can be gone since the last frame
        let has_3d =
            parts.has_any::<Rigidbody>() || parts.has_any::<Collider>() || !self.physics.is_empty();
        let has_2d = parts.has_any::<Rigidbody2D>()
            || parts.has_any::<Collider2D>()
            || !self.physics_2d.is_empty();
        let light = self.light.transform.local_matrix();
        if has_3d {
            self.update_transforms();
            self.physics.update(&mut self.components, &self.objects, &light, delta);
        }
        if has_2d {
            self.update_transforms();
            self.physics_2d.update(&mut self.components, &self.objects, &light, delta);
        }
    }

    // systems

    pub fn add_system<T: SystemBase>(&mut self, mut system: T) {
        self.dispatch_changes();
        // the new system also hears about the components that already exist
        for event in self.components.events() {
            system.on_component_added(event);
        }
        self.systems.push(Box::new(system));
    }

    pub fn remove_system<T: SystemBase>(&mut self) {
        self.systems.retain(|system| {
            let system: &dyn Any = system.as_ref();
            !system.is::<T>()
        });
    }

    fn dispatch_changes(&mut self) {
        let mut systems = std::mem::take(&mut self.systems);
        self.dispatch_changes_to(&mut systems);
        self.systems = systems;
    }

    fn dispatch_changes_to(&mut self, systems: &mut [Box<dyn SystemBase>]) {
        for change in self.components.take_changes() {
            for system in systems.iter_mut() {
                match change {
                    Change::Added(event) => system.on_component_added(event),
                    Change::Removed(event) => system.on_component_removed(event),
                }
            }
        }
    }

    fn run_systems(&mut self, ctx: &mut EngineContext, run: RunSystem) {
        let mut systems = std::mem::take(&mut self.systems);
        for i in 0..systems.len() {
            self.dispatch_changes_to(&mut systems);
            run(systems[i].as_mut(), self, ctx);
        }
        self.dispatch_changes_to(&mut systems);
        // keep the systems that a script added while the others were running
        systems.append(&mut self.systems);
        self.systems = systems;
    }

    // loop

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// Scripts run only while the scene plays. They start again the next time it plays.
    pub fn set_playing(&mut self, playing: bool) {
        if playing != self.playing {
            let effects: Vec<_> = self.components_of::<ParticleSystem>().map(|(o, _)| o).collect();
            for object in effects {
                if let Some(effect) = self.get_component_mut::<ParticleSystem>(object) {
                    effect.live = Default::default();
                }
            }
            let players: Vec<_> = self.components_of::<EffectPlayer>().map(|(o, _)| o).collect();
            for object in players {
                if let Some(player) = self.get_component_mut::<EffectPlayer>(object) {
                    player.live = Default::default();
                }
            }
        }
        self.playing = playing;
    }

    /// The button that Enter and `A` of a gamepad click. None while the player uses the mouse.
    pub fn selected_button(&self) -> Option<EngineObject> {
        self.selected_button.filter(|button| self.contains(*button))
    }

    /// Also one that was destroyed.
    pub(crate) fn selected_or_lost(&self) -> Option<EngineObject> {
        self.selected_button
    }

    /// Selects a button, such as the first one of a menu. It is lost when the button is hidden.
    pub fn select_button(&mut self, button: Option<EngineObject>) {
        self.selected_button = button;
    }

    /// The scripts of this object get `on_click` in the next update.
    pub(crate) fn add_click(&mut self, object: EngineObject) {
        self.clicks.push(object);
    }

    pub(crate) fn take_clicks(&mut self) -> Vec<EngineObject> {
        std::mem::take(&mut self.clicks)
    }

    pub fn start(&mut self, ctx: &mut EngineContext) {
        self.run_systems(ctx, |system, scene, ctx| system.start(scene, ctx));
    }

    pub fn update(&mut self, ctx: &mut EngineContext) {
        self.sync_main_objects();
        self.run_systems(ctx, |system, scene, ctx| system.update(scene, ctx));
        let scripts_moved = self.sync_main_objects();
        self.camera.update(ctx);
        if self.sync_main_objects() || scripts_moved {
            self.update_transforms();
        }
    }

    /// `aspect` is the shape of the target: the window or a FrameBuffer.
    pub fn render(&mut self, ctx: &mut EngineContext, aspect: f32) {
        self.camera.set_aspect(aspect);
        if let Some(skybox) = &mut self.skybox {
            skybox.show(&self.sky, ctx);
        }
        // first, so the see-through objects have it behind them
        match (self.background, &self.skybox) {
            (Background::Color(color), _) => clear_color(color),
            (Background::Sky, Some(skybox)) => {
                skybox.render(&self.camera.view_matrix(), &self.camera.sky_projection());
            }
            (Background::Sky, None) => {}
        }
        self.run_systems(ctx, |system, scene, ctx| system.render(scene, ctx));
    }

    /// Shows the scene through another camera, such as the one of the editor.
    pub fn render_from(&mut self, camera: &mut ECamera, ctx: &mut EngineContext, aspect: f32) {
        std::mem::swap(&mut self.camera, camera);
        self.render(ctx, aspect);
        std::mem::swap(&mut self.camera, camera);
    }

    pub(crate) fn shader_globals(&self, ctx: &EngineContext) -> ShaderGlobalContext {
        let (light_color, light_intensity) = self.light.shown();
        ShaderGlobalContext {
            view: self.camera.view_matrix(),
            projection: self.camera.projection_matrix(),
            drawn_projection: self.camera.clipped_projection(),
            view_pos: self.camera.position(),
            light_position: self.light.source(),
            light_color,
            light_intensity,
            time: ctx.time.total(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecs::manager::{ComponentEvent, ComponentListener};

    #[derive(Default)]
    struct Counter {
        added: usize,
        removed: usize,
    }

    impl SystemBase for Counter {}

    impl ComponentListener for Counter {
        fn on_component_added(&mut self, _event: ComponentEvent) {
            self.added += 1;
        }

        fn on_component_removed(&mut self, _event: ComponentEvent) {
            self.removed += 1;
        }
    }

    fn counter(scene: &Scene) -> Option<(usize, usize)> {
        scene.systems.iter().find_map(|system| {
            let system: &dyn Any = system.as_ref();
            system.downcast_ref::<Counter>().map(|c| (c.added, c.removed))
        })
    }

    #[test]
    fn destroying_an_object_removes_its_children_and_components() {
        let mut scene = Scene::empty(1.0);
        let [a, b, c] = ["a", "b", "c"].map(|name| scene.create_engine_object(name));
        scene.set_parent(b, Some(a));
        scene.set_parent(c, Some(b));
        assert_eq!(scene.root_objects(), vec![a]);

        scene.destroy_engine_object(b);
        assert!(!scene.contains(b) && !scene.contains(c));
        assert!(scene.children(a).is_empty());
        assert!(scene.get_component::<Transform>(c).is_none());
        assert_eq!(scene.find_engine_object("a"), Some(a));
        assert_eq!(scene.find_engine_object("b"), None);
    }

    #[test]
    fn systems_hear_about_components_until_they_are_removed() {
        let mut scene = Scene::empty(1.0);
        scene.create_engine_object("before");
        scene.add_system(Counter::default());
        assert_eq!(counter(&scene), Some((1, 0)));

        let after = scene.create_engine_object("after");
        scene.destroy_engine_object(after);
        scene.dispatch_changes();
        assert_eq!(counter(&scene), Some((2, 1)));

        scene.remove_system::<Counter>();
        assert_eq!(counter(&scene), None);
        assert_eq!(scene.systems.len(), 8);
    }

    #[test]
    fn names_stay_unique() {
        let mut scene = Scene::empty(1.0);
        let cube = scene.create_engine_object("Cube");
        assert_eq!(scene.unique_name("Cube"), "Cube (1)");
        let copy = scene.create_engine_object("Cube (1)");
        assert_eq!(scene.unique_name("Cube (1)"), "Cube (2)");
        assert!(!scene.rename(copy, "Cube") && !scene.rename(copy, "  "));
        assert!(scene.rename(cube, "Box") && scene.rename(copy, "Cube"));
        assert_eq!(scene.find_engine_object("Cube"), Some(copy));

        // a number that is free again is used first
        let names = ["Cube (1)", "Cube (2)", "Cube (3)"];
        let copies = names.map(|name| {
            assert_eq!(scene.unique_name("Cube"), name);
            scene.create_engine_object(name)
        });
        scene.destroy_engine_object(copies[1]);
        assert_eq!(scene.find_engine_object("Cube (2)"), None);
        assert_eq!(scene.unique_name("Cube"), "Cube (2)");
    }

    #[test]
    fn light_children_follow_the_light() {
        let mut scene = Scene::empty(1.0);
        let gizmo = scene.create_engine_object("gizmo");
        scene.attach_to_light(gizmo);
        scene.light.transform.position = Vec3::new(4.0, 5.0, 6.0);
        scene.update_transforms();
        let world = scene.transform(gizmo).world_matrix();
        assert_eq!(world.w_axis.truncate(), Vec3::new(4.0, 5.0, 6.0));
    }
}

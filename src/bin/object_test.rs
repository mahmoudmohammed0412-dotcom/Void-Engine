//! Objects that can be edited from a window (Java: org.example.ObjectTest).
//! Press M to switch between the camera and the window.
use VOID::component::{Material, Mesh, MeshRender, Transform};
use VOID::core::{KeyCode, WindowProps};
use VOID::ecs::{EngineObject, Scene};
use VOID::geometry::{CapsuleGeo, CubeGeo, IGeo, SphereGeo};
use VOID::imgui::element::{
    ImGuiCheckbox, ImGuiColorPicker3, ImGuiInputFloat, ImGuiInputFloat3, ImGuiListBox, ImGuiWindow,
};
use VOID::render::{App, Render, SyncMode, enable_depth_test};
use VOID::{EngineContext, EngineError};
use glam::Vec3;
use imgui::Ui;
use opengl::scripts::{ElFathy, MoveMent, Script, ShapeChanger};

const LIGHT: &str = "Light";

struct ObjectTest {
    scene: Scene,
    window: ImGuiWindow,
    /// The name of the object the window shows.
    shown: Option<String>,
}

fn create_shape(
    ctx: &EngineContext,
    scene: &mut Scene,
    name: &str,
    shape: &impl IGeo,
) -> EngineObject {
    let object = scene.create_engine_object(name);
    scene.add_component(object, Mesh::new(shape));
    scene.add_component(object, Material::stander(ctx));
    scene.add_component(object, MeshRender::default());
    object
}

impl App for ObjectTest {
    fn init(ctx: &mut EngineContext) -> Result<Self, EngineError> {
        let mut window = ImGuiWindow::new("Controlles", 20.0, 20.0, 340.0, 540.0);
        window.add_element(ImGuiColorPicker3::new("Color", Vec3::ONE));
        let names = ["Capsul", "Shpere", "Cube", LIGHT, "ElFathy"];
        window.add_element(ImGuiListBox::new("List", &names));
        window.add_element(ImGuiCheckbox::new("ORColor", false));
        window.add_element(ImGuiInputFloat3::new("position", Vec3::ZERO));
        window.add_element(ImGuiInputFloat3::new("rotation", Vec3::ZERO));
        window.add_element(ImGuiInputFloat3::new("scale", Vec3::ONE));
        window.add_element(ImGuiInputFloat::new("Intensity", 1.0f32));

        let mut scene = Scene::new(ctx);
        let capsule = create_shape(ctx, &mut scene, "Capsul", &CapsuleGeo::new(1.0, 2.0, 100, 30));
        scene.add_component(capsule, MoveMent);
        scene.add_component(capsule, ElFathy);

        let sphere = create_shape(ctx, &mut scene, "Shpere", &SphereGeo::new(1.0, 30, 100));
        scene.transform_mut(sphere).position = Vec3::new(2.0, 0.0, 0.0);

        let cube = create_shape(ctx, &mut scene, "Cube", &CubeGeo);
        scene.add_component(cube, Script::default());
        scene.transform_mut(cube).position = Vec3::new(-2.0, 2.0, 0.0);

        let el_fathy = create_shape(ctx, &mut scene, "ElFathy", &SphereGeo::default());
        scene.add_component(el_fathy, ElFathy);
        scene.add_component(el_fathy, ShapeChanger::default());

        let light = create_shape(ctx, &mut scene, LIGHT, &SphereGeo::default());
        scene.transform_mut(light).scale = Vec3::splat(0.2);

        scene.set_parent(sphere, Some(capsule));
        scene.set_parent(cube, Some(sphere));
        scene.attach_to_light(light);
        scene.start(ctx);
        enable_depth_test();
        Ok(Self { scene, window, shown: None })
    }

    fn on_render(&mut self, ctx: &mut EngineContext, ui: &Ui) {
        if ctx.input.is_key_pressed(KeyCode::M) {
            ctx.mouse.toggle_cursor();
        }
        self.edit_selected();
        self.scene.update(ctx);
        self.scene.render(ctx, ctx.aspect_ratio());
        self.window.render(ui);
    }
}

impl ObjectTest {
    /// Loads the values when the selection changes, then writes them back every frame.
    fn edit_selected(&mut self) {
        let Some(selected) = self.window.element::<ImGuiListBox>("List").selected_item() else {
            return;
        };
        let selected = selected.to_string();
        let is_light = selected == LIGHT;
        let object = self.scene.find_engine_object(&selected);

        if self.shown.as_ref() != Some(&selected) {
            let transform = if is_light {
                &self.scene.light.transform
            } else {
                let Some(object) = object else { return };
                self.scene.transform(object)
            };
            let &Transform { position, rotation, scale, .. } = transform;
            self.window.element::<ImGuiInputFloat3>("position").value = position;
            self.window.element::<ImGuiInputFloat3>("rotation").value = rotation;
            self.window.element::<ImGuiInputFloat3>("scale").value = scale;
            self.window.element::<ImGuiInputFloat>("Intensity").value = self.scene.light.intensity;
            self.shown = Some(selected);
        }

        let color = self.window.element::<ImGuiColorPicker3>("Color").value;
        let has_color = self.window.element::<ImGuiCheckbox>("ORColor").value;
        let position = self.window.element::<ImGuiInputFloat3>("position").value;
        let rotation = self.window.element::<ImGuiInputFloat3>("rotation").value;
        let scale = self.window.element::<ImGuiInputFloat3>("scale").value;
        let transform = if is_light {
            self.scene.light.color = color;
            self.scene.light.intensity = self.window.element::<ImGuiInputFloat>("Intensity").value;
            &mut self.scene.light.transform
        } else {
            let Some(object) = object else { return };
            if let Some(material) = self.scene.get_component_mut::<Material>(object) {
                material.set_uniform("color", color);
                material.set_uniform("hasColor", has_color);
            }
            self.scene.transform_mut(object)
        };
        transform.position = position;
        transform.rotation = rotation;
        transform.scale = scale;
    }
}

fn main() -> Result<(), EngineError> {
    Render::new(WindowProps::new("objectTest", 800, 600), SyncMode::VsyncOn)?.run::<ObjectTest>()
}

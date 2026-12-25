use glam::Vec2;
use imgui::Ui;

use super::actions::{find_local_bounds, has_collider};
use super::{EditorContext, style, widgets};
use VOID::component::Parent;
use VOID::ecs::{EngineObject, Scene};
use VOID::physics::{Collider, Collider2D, Collider2DShape, Rigidbody, Rigidbody2D};
use VOID::sprite::SpriteRender;

const MAX: f32 = 1000.0;

pub(super) fn has_3d(scene: &Scene, object: EngineObject) -> bool {
    scene.get_component::<Rigidbody>(object).is_some()
        || scene.get_component::<Collider>(object).is_some()
}

pub(super) fn has_2d(scene: &Scene, object: EngineObject) -> bool {
    scene.get_component::<Rigidbody2D>(object).is_some()
        || scene.get_component::<Collider2D>(object).is_some()
}

/// True when the object or something below it has a 2D collider.
pub(super) fn has_collider_2d(scene: &Scene, object: EngineObject) -> bool {
    scene.get_component::<Collider2D>(object).is_some()
        || scene.children(object).into_iter().any(|child| has_collider_2d(scene, child))
}

/// Covers the sprite or the mesh of the object, or of its children.
pub(super) fn fit_collider_2d(scene: &Scene, object: EngineObject) -> Collider2D {
    find_local_bounds(scene, object).map_or_else(Collider2D::default, Collider2D::fit_bounds)
}

/// Gives an object and everything below it the 2D version of its physics.
pub(super) fn convert_to_2d(scene: &mut Scene, object: EngineObject) {
    if let Some(body) = scene.get_component::<Rigidbody>(object) {
        let body = Rigidbody2D::from(body);
        scene.remove_component::<Rigidbody>(object);
        scene.add_component(object, body);
    }
    if let Some(collider) = scene.get_component::<Collider>(object) {
        // a mesh has no 2D version, so it becomes a box
        let flat = Collider2D::from_3d(collider).unwrap_or_else(|| fit_collider_2d(scene, object));
        scene.remove_component::<Collider>(object);
        scene.add_component(object, flat);
    }
    for child in scene.children(object) {
        convert_to_2d(scene, child);
    }
}

/// All sprites with 3D physics. A body changes together with its colliders.
pub(super) fn convert_sprites(scene: &mut Scene) -> usize {
    let is_flat = |object: &EngineObject| {
        let body = scene.get_component::<Rigidbody>(*object);
        has_3d(scene, *object)
            && (body.is_some_and(Rigidbody::is_flat)
                || scene.get_component::<SpriteRender>(*object).is_some())
    };
    let sprites: Vec<_> = scene.objects().into_iter().filter(is_flat).collect();
    for object in &sprites {
        let root = body_root(scene, *object);
        convert_to_2d(scene, root);
    }
    sprites.len()
}

/// The highest parent with a 3D body, or the object itself.
fn body_root(scene: &Scene, object: EngineObject) -> EngineObject {
    let mut root = object;
    let mut next = Some(object);
    while let Some(object) = next {
        if scene.get_component::<Rigidbody>(object).is_some() {
            root = object;
        }
        next = match scene.transform(object).parent() {
            Some(Parent::Object(parent)) => Some(parent),
            _ => None,
        };
    }
    root
}

/// Offers 2D physics to a sprite that has 3D physics.
pub(super) fn draw_convert(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    let is_flat = ctx.scene.get_component::<Rigidbody>(object).is_some_and(Rigidbody::is_flat);
    if !is_flat && ctx.scene.get_component::<SpriteRender>(object).is_none() {
        return;
    }
    if ui.button_with_size("Convert to 2D physics", [-1.0, 0.0]) {
        let root = body_root(ctx.scene, object);
        convert_to_2d(ctx.scene, root);
    }
    if ui.is_item_hovered() {
        ui.tooltip_text("Faster, but it does not touch 3D objects any more");
    }
}

pub(super) fn draw_collider(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    let fitted = fit_collider_2d(ctx.scene, object);
    let Some(collider) = ctx.scene.get_component_mut::<Collider2D>(object) else { return };

    let current = collider.shape.name();
    if let Some(index) = widgets::combo(ui, "Shape", current, &Collider2DShape::NAMES)
        && Collider2DShape::NAMES[index] != current
    {
        collider.shape = fitted_shape(index, &fitted);
        collider.center = fitted.center;
    }
    match &mut collider.shape {
        Collider2DShape::Box { size } => {
            widgets::vec2(ui, "Size", size, 0.02);
            *size = size.max(Vec2::ZERO);
        }
        Collider2DShape::Circle { radius } => {
            widgets::float(ui, "Radius", radius, 0.01, MAX, 0.01);
        }
        Collider2DShape::Capsule { radius, height } => {
            widgets::float(ui, "Radius", radius, 0.01, MAX, 0.01);
            widgets::float(ui, "Height", height, 0.0, MAX, 0.01);
        }
        Collider2DShape::Polygon { points } => draw_points(ui, points),
    }
    widgets::vec2(ui, "Center", &mut collider.center, 0.02);
    widgets::checkbox(ui, "Is Trigger", &mut collider.is_trigger);
    widgets::checkbox(ui, "One Way", &mut collider.one_way);
    widgets::help(ui, "A platform: others land on its upper side and pass through from below");
    widgets::float(ui, "Friction", &mut collider.friction, 0.0, 10.0, 0.01);
    widgets::float(ui, "Bounciness", &mut collider.bounciness, 0.0, 1.0, 0.01);
    if ui.button_with_size("Fit to object", [-1.0, 0.0]) {
        (collider.shape, collider.center) = (fitted.shape, fitted.center);
    }
}

/// The shape with this place in the list, as big as the box around the object.
fn fitted_shape(index: usize, fitted: &Collider2D) -> Collider2DShape {
    let Collider2DShape::Box { size } = fitted.shape else { return fitted.shape.clone() };
    let mut shape = Collider2DShape::all().into_iter().nth(index).unwrap_or(fitted.shape.clone());
    match &mut shape {
        Collider2DShape::Box { size: sides } => *sides = size,
        Collider2DShape::Circle { radius } => *radius = size.max_element() / 2.0,
        Collider2DShape::Capsule { radius, height } => {
            *radius = size.x / 2.0;
            *height = (size.y - size.x).max(0.0);
        }
        Collider2DShape::Polygon { points } => points.iter_mut().for_each(|point| *point *= size),
    }
    shape
}

fn draw_points(ui: &Ui, points: &mut Vec<Vec2>) {
    for (index, point) in points.iter_mut().enumerate() {
        widgets::vec2(ui, &format!("Corner {}", index + 1), point, 0.01);
    }
    let width = (ui.content_region_avail()[0] - ui.clone_style().item_spacing[0]) / 2.0;
    if ui.button_with_size("Add corner", [width, 0.0])
        && let (Some(first), Some(last)) = (points.first(), points.last())
    {
        points.push((*first + *last) / 2.0);
    }
    ui.same_line();
    ui.disabled(points.len() <= 3, || {
        if ui.button_with_size("Remove last", [width, 0.0]) {
            points.pop();
        }
    });
}

pub(super) fn draw_rigidbody(ui: &Ui, ctx: &mut EditorContext, object: EngineObject) {
    let collides = has_collider_2d(ctx.scene, object);
    let has_wrong = !collides && has_collider(ctx.scene, object);
    let Some(body) = ctx.scene.get_component_mut::<Rigidbody2D>(object) else { return };
    widgets::float(ui, "Mass", &mut body.mass, 0.001, 100_000.0, 0.02);
    widgets::float(ui, "Drag", &mut body.drag, 0.0, 100.0, 0.01);
    widgets::float(ui, "Angular Drag", &mut body.angular_drag, 0.0, 100.0, 0.01);
    widgets::float(ui, "Gravity Scale", &mut body.gravity_scale, -100.0, 100.0, 0.01);
    widgets::help(ui, "0 floats, 2 falls twice as fast");
    widgets::checkbox(ui, "Is Kinematic", &mut body.is_kinematic);
    widgets::checkbox(ui, "Continuous", &mut body.continuous);
    widgets::checkbox(ui, "Freeze X", &mut body.freeze_position[0]);
    widgets::checkbox(ui, "Freeze Y", &mut body.freeze_position[1]);
    widgets::checkbox(ui, "Freeze Turn", &mut body.freeze_rotation);
    widgets::vec2(ui, "Velocity", &mut body.velocity, 0.05);
    let text = match (collides, has_wrong) {
        (true, _) => return,
        (false, true) => "it needs a Collider 2D, a Collider is only for 3D",
        (false, false) => "add a Collider 2D, or it falls through all",
    };
    ui.text_colored(style::get().colors.warning.array(), text);
}

#[cfg(test)]
mod tests {
    use super::*;
    use VOID::physics::ColliderShape;

    #[test]
    fn sprites_change_with_their_children_and_the_rest_stays() {
        let mut scene = Scene::for_tests();
        let [player, foot, crate_3d] =
            ["player", "foot", "crate"].map(|name| scene.create_engine_object(name));
        scene.set_parent(foot, Some(player));
        scene.add_component(player, SpriteRender::default());
        let mut body = Rigidbody::flat();
        body.mass = 3.0;
        scene.add_component(player, body);
        scene.add_component(foot, Collider::new(ColliderShape::Sphere { radius: 0.3 }));
        scene.add_component(crate_3d, Rigidbody::default());

        assert_eq!(convert_sprites(&mut scene), 1);
        let body = scene.get_component::<Rigidbody2D>(player).unwrap();
        assert!(body.mass == 3.0 && !body.freeze_rotation);
        let collider = scene.get_component::<Collider2D>(foot).unwrap();
        assert_eq!(collider.shape, Collider2DShape::Circle { radius: 0.3 });
        assert!(!has_3d(&scene, player) && !has_3d(&scene, foot));
        assert!(has_3d(&scene, crate_3d) && !has_2d(&scene, crate_3d));
    }
}

use std::f32::consts::{PI, TAU};

use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};

use crate::component::{Component, Mesh};
use crate::geometry::Primitive;

/// A flat ground gets this thickness, so nothing falls through it.
const PLANE_THICKNESS: f32 = 0.2;
/// So 2D objects touch when their z positions are a little different.
const FLAT_THICKNESS: f32 = 1.0;
/// The lines of a bigger mesh would hide it.
const MAX_LINE_TRIANGLES: usize = 2000;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ColliderShape {
    Box {
        size: Vec3,
    },
    Sphere {
        radius: f32,
    },
    /// `height` is without the two half spheres, like the Capsule mesh.
    Capsule {
        radius: f32,
        height: f32,
    },
    /// The mesh of the object. When the object moves or is a trigger, the holes are filled.
    Mesh,
}

impl ColliderShape {
    pub const ALL: [Self; 4] = [
        Self::Box { size: Vec3::ONE },
        Self::Sphere { radius: 0.5 },
        Self::Capsule { radius: 0.5, height: 1.0 },
        Self::Mesh,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Box { .. } => "Box",
            Self::Sphere { .. } => "Sphere",
            Self::Capsule { .. } => "Capsule",
            Self::Mesh => "Mesh",
        }
    }
}

/// The solid part of an object. Without a Rigidbody, on itself or on a parent, it never falls.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Collider {
    pub shape: ColliderShape,
    /// The middle of the shape, relative to the object. A Mesh does not use it.
    pub center: Vec3,
    /// Others pass through it, and scripts get `on_trigger_enter`.
    pub is_trigger: bool,
    /// 0 is ice.
    pub friction: f32,
    /// 1 gives all the speed back.
    pub bounciness: f32,
}

impl Component for Collider {}

impl Default for Collider {
    fn default() -> Self {
        Self::new(ColliderShape::ALL[0])
    }
}

impl Collider {
    pub fn new(shape: ColliderShape) -> Self {
        Self { shape, center: Vec3::ZERO, is_trigger: false, friction: 0.5, bounciness: 0.0 }
    }

    /// The simplest shape that covers the mesh.
    pub fn fit_mesh(mesh: &Mesh) -> Self {
        match mesh.primitive() {
            Some(Primitive::Cube) => Self::fit_bounds(mesh.bounds()),
            Some(Primitive::Sphere { radius, .. }) => Self::new(ColliderShape::Sphere { radius }),
            Some(Primitive::Capsule { radius, height, .. }) => {
                Self::new(ColliderShape::Capsule { radius, height })
            }
            Some(Primitive::Plane { size, .. }) => Self {
                center: Vec3::NEG_Y * PLANE_THICKNESS / 2.0,
                ..Self::new(ColliderShape::Box { size: Vec3::new(size, PLANE_THICKNESS, size) })
            },
            None => Self::new(ColliderShape::Mesh),
        }
    }

    /// A box from the lowest to the highest corner.
    pub fn fit_bounds([low, high]: [Vec3; 2]) -> Self {
        let mut size = (high - low).max(Vec3::splat(0.01));
        if high.z - low.z < 0.01 {
            size.z = FLAT_THICKNESS;
        }
        Self { center: (low + high) / 2.0, ..Self::new(ColliderShape::Box { size }) }
    }

    /// The outline of the shape in the world, for the editor.
    pub fn lines(&self, mesh: Option<&Mesh>, world: Mat4) -> Vec<[Vec3; 2]> {
        let (scale, rotation, _) = world.to_scale_rotation_translation();
        let scale = scale.abs();
        let center = world.transform_point3(self.center);
        let place = |point: Vec3| center + rotation * point;
        let mut lines = Vec::new();
        match self.shape {
            ColliderShape::Box { size } => push_box(&mut lines, size * scale / 2.0, place),
            ColliderShape::Sphere { radius } => {
                let radius = radius * scale.max_element();
                for [a, b] in [[Vec3::X, Vec3::Y], [Vec3::Y, Vec3::Z], [Vec3::Z, Vec3::X]] {
                    push_arc(&mut lines, a * radius, b * radius, TAU, place);
                }
            }
            ColliderShape::Capsule { radius, height } => {
                let radius = radius * scale.x.max(scale.z);
                let end = Vec3::Y * height * scale.y / 2.0;
                for side in [1.0, -1.0] {
                    let place = |point| place(end * side + point);
                    push_arc(&mut lines, Vec3::X * radius, Vec3::Z * radius, TAU, place);
                    for axis in [Vec3::X, Vec3::Z] {
                        push_arc(&mut lines, axis * radius, Vec3::Y * side * radius, PI, place);
                    }
                }
                for side in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
                    lines.push([place(side * radius - end), place(side * radius + end)]);
                }
            }
            ColliderShape::Mesh => {
                let Some(mesh) = mesh else { return lines };
                let (triangles, _) = mesh.indices().as_chunks::<3>();
                if triangles.len() > MAX_LINE_TRIANGLES {
                    let [low, high] = mesh.bounds();
                    let middle = (low + high) / 2.0;
                    let place = |point| world.transform_point3(middle + point);
                    push_box(&mut lines, (high - low) / 2.0, place);
                    return lines;
                }
                for triangle in triangles {
                    let [a, b, c] = triangle.map(|index| {
                        world.transform_point3(mesh.geometry().vertex[index as usize])
                    });
                    lines.extend([[a, b], [b, c], [c, a]]);
                }
            }
        }
        lines
    }
}

fn push_box(lines: &mut Vec<[Vec3; 2]>, half: Vec3, place: impl Fn(Vec3) -> Vec3) {
    let corner = |index: usize| {
        let side = |axis: usize| if index >> axis & 1 == 1 { half[axis] } else { -half[axis] };
        place(Vec3::new(side(0), side(1), side(2)))
    };
    for start in 0..8 {
        for axis in (0..3).filter(|axis| start >> axis & 1 == 0) {
            lines.push([corner(start), corner(start | 1 << axis)]);
        }
    }
}

/// From `a` through `b`.
fn push_arc(
    lines: &mut Vec<[Vec3; 2]>,
    a: Vec3,
    b: Vec3,
    angle: f32,
    place: impl Fn(Vec3) -> Vec3,
) {
    const STEPS: usize = 24;
    let point = |step: usize| {
        let (sin, cos) = (angle * step as f32 / STEPS as f32).sin_cos();
        place(a * cos + b * sin)
    };
    lines.extend((0..STEPS).map(|step| [point(step), point(step + 1)]));
}

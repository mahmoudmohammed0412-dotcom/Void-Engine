use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Mat4, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use super::{Collider, ColliderShape};
use crate::component::Component;

const MIN_SIZE: f32 = 0.01;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Collider2DShape {
    Box {
        size: Vec2,
    },
    Circle {
        radius: f32,
    },
    /// `height` is without the two half circles.
    Capsule {
        radius: f32,
        height: f32,
    },
    /// The corners, one after the other. The sides must not cross each other.
    Polygon {
        points: Vec<Vec2>,
    },
}

impl Collider2DShape {
    pub const NAMES: [&str; 4] = ["Box", "Circle", "Capsule", "Polygon"];

    pub fn all() -> [Self; 4] {
        // a pentagon
        let corner = |index: i32| Vec2::from_angle(FRAC_PI_2 + TAU * index as f32 / 5.0) * 0.5;
        [
            Self::Box { size: Vec2::ONE },
            Self::Circle { radius: 0.5 },
            Self::Capsule { radius: 0.5, height: 1.0 },
            Self::Polygon { points: (0..5).map(corner).collect() },
        ]
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Box { .. } => "Box",
            Self::Circle { .. } => "Circle",
            Self::Capsule { .. } => "Capsule",
            Self::Polygon { .. } => "Polygon",
        }
    }
}

/// The solid part of an object in the 2D physics. Without a `Rigidbody2D`, on itself or on a
/// parent, it never falls. It never touches a `Collider`, and its z position does not matter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Collider2D {
    pub shape: Collider2DShape,
    /// The middle of the shape, relative to the object.
    pub center: Vec2,
    /// Others pass through it, and scripts get `on_trigger_enter`.
    pub is_trigger: bool,
    /// Others only land on its upper side, and pass through from below.
    pub one_way: bool,
    /// 0 is ice.
    pub friction: f32,
    /// 1 gives all the speed back.
    pub bounciness: f32,
}

impl Component for Collider2D {}

impl Default for Collider2D {
    fn default() -> Self {
        Self::new(Collider2DShape::Box { size: Vec2::ONE })
    }
}

impl Collider2D {
    pub fn new(shape: Collider2DShape) -> Self {
        Self {
            shape,
            center: Vec2::ZERO,
            is_trigger: false,
            one_way: false,
            friction: 0.5,
            bounciness: 0.0,
        }
    }

    /// A box from the lowest to the highest corner. It ignores z.
    pub fn fit_bounds([low, high]: [Vec3; 2]) -> Self {
        let (low, high) = (low.truncate(), high.truncate());
        let size = (high - low).max(Vec2::splat(MIN_SIZE));
        Self { center: (low + high) / 2.0, ..Self::new(Collider2DShape::Box { size }) }
    }

    /// The same collider without its z. None for a mesh.
    pub fn from_3d(collider: &Collider) -> Option<Self> {
        let shape = match collider.shape {
            ColliderShape::Box { size } => Collider2DShape::Box { size: size.truncate() },
            ColliderShape::Sphere { radius } => Collider2DShape::Circle { radius },
            ColliderShape::Capsule { radius, height } => {
                Collider2DShape::Capsule { radius, height }
            }
            ColliderShape::Mesh => return None,
        };
        Some(Self {
            shape,
            center: collider.center.truncate(),
            is_trigger: collider.is_trigger,
            one_way: false,
            friction: collider.friction,
            bounciness: collider.bounciness,
        })
    }

    /// The outline of the shape in the world, for the editor.
    pub fn lines(&self, world: Mat4) -> Vec<[Vec3; 2]> {
        let (scale, rotation, _) = world.to_scale_rotation_translation();
        let size = scale.truncate().abs();
        let center = world.transform_point3(self.center.extend(0.0));
        let points: Vec<Vec2> = match &self.shape {
            Collider2DShape::Box { size: sides } => {
                let half = *sides * size / 2.0;
                vec![-half, Vec2::new(half.x, -half.y), half, Vec2::new(-half.x, half.y)]
            }
            Collider2DShape::Circle { radius } => arc(radius * size.max_element(), 0.0, TAU),
            Collider2DShape::Capsule { radius, height } => {
                let end = Vec2::Y * height * size.y / 2.0;
                let up = arc(radius * size.x, 0.0, PI).into_iter().map(|point| point + end);
                let down = arc(radius * size.x, PI, PI).into_iter().map(|point| point - end);
                up.chain(down).collect()
            }
            Collider2DShape::Polygon { points } => {
                points.iter().map(|point| *point * scale.truncate()).collect()
            }
        };
        let place = |point: Vec2| center + rotation * point.extend(0.0);
        let next = points.iter().cycle().skip(1);
        points.iter().zip(next).map(|(a, b)| [place(*a), place(*b)]).collect()
    }
}

fn arc(radius: f32, start: f32, angle: f32) -> Vec<Vec2> {
    const STEPS: usize = 24;
    let point = |step| Vec2::from_angle(start + angle * step as f32 / STEPS as f32) * radius;
    (0..=STEPS).map(point).collect()
}

/// Twice the area. It is positive when the corners go against the clock.
fn area(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    (b - a).perp_dot(c - a)
}

/// Cuts a polygon into triangles, one corner after the other. None when its sides cross.
pub(super) fn triangles(points: &[Vec2]) -> Option<Vec<[Vec2; 3]>> {
    let mut left = points.to_vec();
    left.dedup();
    if left.len() > 1 && left.first() == left.last() {
        left.pop();
    }
    if left.len() < 3 || !left.iter().all(|point| point.is_finite()) {
        return None;
    }
    let twice: f32 = (0..left.len()).map(|i| left[i].perp_dot(left[(i + 1) % left.len()])).sum();
    if twice < 0.0 {
        left.reverse();
    }
    let mut triangles = Vec::new();
    while left.len() > 3 {
        let count = left.len();
        let corner = |i: usize| [left[(i + count - 1) % count], left[i], left[(i + 1) % count]];
        let ear = (0..count).find(|i| {
            let [a, b, c] = corner(*i);
            let inside = |p: &Vec2| {
                ![a, b, c].contains(p)
                    && area(a, b, *p) >= 0.0
                    && area(b, c, *p) >= 0.0
                    && area(c, a, *p) >= 0.0
            };
            area(a, b, c) >= 0.0 && !left.iter().any(inside)
        })?;
        triangles.push(corner(ear));
        left.remove(ear);
    }
    triangles.push([left[0], left[1], left[2]]);
    // corners on a straight line give empty ones
    triangles.retain(|[a, b, c]| area(*a, *b, *c) > 1e-7);
    (!triangles.is_empty()).then_some(triangles)
}

pub(super) fn is_convex(points: &[Vec2]) -> bool {
    let count = points.len();
    let turns =
        (0..count).map(|i| area(points[i], points[(i + 1) % count], points[(i + 2) % count]));
    let (low, high) = turns.fold((0.0f32, 0.0f32), |(low, high), t| (low.min(t), high.max(t)));
    low >= 0.0 || high <= 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_polygon_is_cut_into_triangles() {
        // the letter L, in both directions
        let mut l = [(0, 0), (2, 0), (2, 1), (1, 1), (1, 3), (0, 3)]
            .map(|(x, y)| Vec2::new(x as f32, y as f32));
        for _ in 0..2 {
            assert!(!is_convex(&l));
            let parts = triangles(&l).unwrap();
            let sum: f32 = parts.iter().map(|[a, b, c]| area(*a, *b, *c) / 2.0).sum();
            assert!((sum - 4.0).abs() < 1e-5, "{sum}");
            l.reverse();
        }
        assert!(triangles(&l[..2]).is_none());
        assert!(triangles(&[Vec2::ZERO, Vec2::X, Vec2::X * 2.0]).is_none());
        let Collider2DShape::Polygon { points } = &Collider2DShape::all()[3] else { panic!() };
        assert!(is_convex(points));
    }

    #[test]
    fn a_box_fits_a_sprite() {
        let fitted = Collider2D::fit_bounds([Vec3::new(-1.0, 0.0, 0.0), Vec3::new(1.0, 3.0, 0.0)]);
        assert_eq!(fitted.shape, Collider2DShape::Box { size: Vec2::new(2.0, 3.0) });
        assert_eq!(fitted.center, Vec2::new(0.0, 1.5));
        assert_eq!(fitted.lines(Mat4::IDENTITY).len(), 4);
    }
}

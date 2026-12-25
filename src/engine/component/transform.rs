use glam::{EulerRot, Mat4, Quat, Vec3};

use super::Component;
use crate::ecs::EngineObject;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parent {
    Object(EngineObject),
    /// The object follows the scene light.
    Light,
}

#[derive(Clone, Debug)]
pub struct Transform {
    pub position: Vec3,
    /// Degrees around x, y and z.
    pub rotation: Vec3,
    pub scale: Vec3,
    pub(crate) parent: Option<Parent>,
    pub(crate) children: Vec<EngineObject>,
    pub(crate) world_matrix: Mat4,
    /// The RenderSystem does not know the new world matrix yet.
    pub(crate) moved: bool,
}

impl Component for Transform {}

impl Default for Transform {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            parent: None,
            children: Vec::new(),
            world_matrix: Mat4::IDENTITY,
            moved: false,
        }
    }
}

impl Transform {
    pub fn at(position: Vec3) -> Self {
        Self { position, ..Self::default() }
    }

    pub fn parent(&self) -> Option<Parent> {
        self.parent
    }

    pub fn children(&self) -> &[EngineObject] {
        &self.children
    }

    /// Updated by the TransformSystem once per frame.
    pub fn world_matrix(&self) -> Mat4 {
        self.world_matrix
    }

    /// translate, then rotate x y z, then scale.
    pub fn local_matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.local_rotation(), self.position)
    }

    pub fn local_rotation(&self) -> Quat {
        let [x, y, z] = self.rotation.to_array().map(f32::to_radians);
        Quat::from_euler(EulerRot::XYZ, x, y, z)
    }

    /// The same rotation can be written in several ways. This takes the one that is nearest to
    /// the old numbers, so they do not jump from 180 to -180.
    pub fn set_local_rotation(&mut self, rotation: Quat) {
        let (x, y, z) = rotation.to_euler(EulerRot::XYZ);
        let angles = Vec3::new(x, y, z).map(f32::to_degrees);
        let other = Vec3::new(angles.x + 180.0, 180.0 - angles.y, angles.z + 180.0);
        let old = self.rotation;
        let [a, b] =
            [angles, other].map(|angles| angles - ((angles - old) / 360.0).round() * 360.0);
        self.rotation = if a.distance(old) <= b.distance(old) { a } else { b };
    }

    pub(crate) fn set_local_matrix(&mut self, matrix: Mat4) {
        let (scale, rotation, position) = matrix.to_scale_rotation_translation();
        let (x, y, z) = rotation.to_euler(EulerRot::XYZ);
        self.position = position;
        self.rotation = Vec3::new(x, y, z).map(f32::to_degrees);
        self.scale = scale;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning_does_not_jump() {
        let mut transform = Transform::default();
        for step in 1..=40 {
            let turned = transform.local_rotation() * Quat::from_rotation_y(10f32.to_radians());
            transform.set_local_rotation(turned);
            let expected = Vec3::new(0.0, step as f32 * 10.0, 0.0);
            assert!(transform.rotation.abs_diff_eq(expected, 0.1), "{}", transform.rotation);
        }
    }

    #[test]
    fn matches_the_java_rotation_order() {
        let transform = Transform {
            position: Vec3::new(1.0, 2.0, 3.0),
            rotation: Vec3::new(20.0, 40.0, 60.0),
            scale: Vec3::new(1.0, 2.0, 3.0),
            ..Default::default()
        };
        // JOML: identity().translate(p).rotateXYZ(r).scale(s)
        let expected = Mat4::from_translation(transform.position)
            * Mat4::from_rotation_x(20f32.to_radians())
            * Mat4::from_rotation_y(40f32.to_radians())
            * Mat4::from_rotation_z(60f32.to_radians())
            * Mat4::from_scale(transform.scale);
        assert!(transform.local_matrix().abs_diff_eq(expected, 1e-5));

        let mut copy = Transform::default();
        copy.set_local_matrix(expected);
        assert!(copy.rotation.abs_diff_eq(transform.rotation, 1e-3));
        assert!(copy.scale.abs_diff_eq(transform.scale, 1e-4));
    }
}

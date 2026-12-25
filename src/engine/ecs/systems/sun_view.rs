use glam::camera::rh::proj::opengl;
use glam::{Mat3, Mat4, Vec3};

use crate::render::CASCADES;
use crate::shader::Uniform;

/// Where each map ends, as a part of the shadow distance.
const ENDS: [f32; CASCADES] = [0.1, 0.34, 1.0];

/// The world as the light sees it, for one picture of its shadows.
#[derive(Clone, Copy, Debug)]
pub(super) struct LightView {
    pub view: Mat4,
    pub projection: Mat4,
    /// How wide a pixel of the map is in the world. For a spot, one unit away from it.
    pub pixel: f32,
}

/// All that a shader needs to know about the shadows.
#[derive(Clone, Copy, Debug)]
pub(super) struct SunView {
    pub cascades: [LightView; CASCADES],
    /// The direction to the light.
    sun: Vec3,
    strength: f32,
}

/// The axes of the light. Z goes to the light.
fn axes_of(sun: Vec3) -> Mat3 {
    // straight up, any side can be the upper one
    let up = if sun.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
    let right = up.cross(sun).normalize();
    Mat3::from_cols(right, sun.cross(right), sun)
}

/// From -1..1 to the place in the texture.
fn to_texture() -> Mat4 {
    Mat4::from_translation(Vec3::splat(0.5)) * Mat4::from_scale(Vec3::splat(0.5))
}

impl LightView {
    /// Nothing closer to a spotlight throws a shadow, or its own bulb hides all the light.
    const SPOT_NEAR: f32 = 0.2;

    /// `front` is where the light looks. None when it does not reach far enough for shadows.
    pub fn spot(
        position: Vec3,
        front: Vec3,
        half_angle: f32,
        range: f32,
        size: u32,
    ) -> Option<Self> {
        if range <= Self::SPOT_NEAR * 2.0 {
            return None;
        }
        let to_light = axes_of(-front).transpose();
        let view = Mat4::from_mat3(to_light) * Mat4::from_translation(-position);
        let projection = opengl::perspective(half_angle * 2.0, 1.0, Self::SPOT_NEAR, range);
        let pixel = 2.0 * half_angle.tan() / size as f32;
        view.is_finite().then_some(Self { view, projection, pixel })
    }

    /// From the world to the place in the map.
    pub fn matrix(&self) -> Mat4 {
        to_texture() * self.projection * self.view
    }
}

impl SunView {
    /// `size` is how many pixels wide a map is. None when the light has no direction.
    pub fn new(
        light_position: Vec3,
        strength: f32,
        camera: (&Mat4, &Mat4),
        distance: f32,
        size: u32,
    ) -> Option<Self> {
        let sun = light_position.try_normalize()?;
        let (view, projection) = camera;
        let (from_picture, to_world) = (projection.inverse(), view.inverse());
        // the four lines at the edges of the view
        let lines = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
            .map(|(x, y)| [-1.0, 1.0].map(|z| from_picture.project_point3(Vec3::new(x, y, z))));
        let depths = lines[0].map(|point| -point.z);
        let to_light = axes_of(sun).transpose();

        let mut start = 0.0;
        let cascades = ENDS.map(|end| {
            let part = |depth: f32| (depth - depths[0]) / (depths[1] - depths[0]);
            let range = [start, end * distance].map(|depth: f32| part(depth).clamp(0.0, 1.0));
            start = end * distance;
            let corners = lines.map(|[near, far]| range.map(|part| near.lerp(far, part)));
            let corners = corners.as_flattened();
            let center = corners.iter().sum::<Vec3>() / corners.len() as f32;
            let radius = corners.iter().map(|c| c.distance(center)).fold(0.0, f32::max);
            // always the same size and whole pixels, or the edges move with the camera
            let radius = ((radius * 16.0).ceil() / 16.0).max(1.0 / 16.0);
            let pixel = 2.0 * radius / size as f32;
            let place = to_light * to_world.transform_point3(center);
            let place = ((place / pixel).floor() * pixel).with_z(place.z);
            LightView {
                view: Mat4::from_translation(-place) * Mat4::from_mat3(to_light),
                projection: opengl::orthographic(-radius, radius, -radius, radius, -radius, radius),
                pixel,
            }
        });
        let sees = cascades.iter().all(|cascade| cascade.view.is_finite());
        sees.then_some(Self { cascades, sun, strength: strength.clamp(0.0, 1.0) })
    }

    pub fn upload(&self, uniforms: &Uniform) {
        // the shaders without the function do not have it
        if !uniforms.has_uniform("_ShadowStrength") {
            return;
        }
        uniforms.set_float("_ShadowStrength", self.strength);
        uniforms.set_vec3("_ShadowSun", self.sun);
        uniforms.set_vec3("_ShadowPixel", Vec3::from(self.cascades.map(|cascade| cascade.pixel)));
        for (index, cascade) in self.cascades.iter().enumerate() {
            uniforms.set_mat4(&format!("_ShadowMatrix[{index}]"), &cascade.matrix());
        }
    }

    /// For a program that was used with shadows before.
    pub fn switch_off(uniforms: &Uniform) {
        if uniforms.has_uniform("_ShadowStrength") {
            uniforms.set_float("_ShadowStrength", 0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::{Frustum, Sight, WorldBox};

    fn sun_view(eye: Vec3, sun: Vec3) -> SunView {
        let view = Mat4::from_rotation_x(0.3) * Mat4::from_translation(-eye);
        let projection = opengl::perspective(1.0, 1.5, 0.01, 1000.0);
        SunView::new(sun, 1.0, (&view, &projection), 60.0, 2048).unwrap()
    }

    #[test]
    fn the_maps_cover_what_the_camera_sees() {
        for sun in [Vec3::new(0.0, 5.0, 3.0), Vec3::Y, Vec3::new(-4.0, 0.1, 0.0)] {
            let eye = Vec3::new(3.0, 2.0, 7.0);
            let sun_view = sun_view(eye, sun);
            let front = Mat4::from_rotation_x(-0.3).transform_vector3(Vec3::NEG_Z);
            for (cascade, depth) in sun_view.cascades.iter().zip([3.0, 12.0, 40.0]) {
                let point = WorldBox { center: eye + front * depth, half: Vec3::ZERO };
                let frustum = Frustum::new(cascade.projection * cascade.view);
                assert_eq!(frustum.look(point), Sight::Inside);
                // a thing far up in the light throws a shadow into it
                let high = WorldBox { center: point.center + sun.normalize() * 500.0, ..point };
                assert_eq!(frustum.look(high), Sight::Outside);
                assert_ne!(frustum.without_near().look(high), Sight::Outside);
            }
        }
    }

    #[test]
    fn a_moving_camera_moves_the_maps_by_whole_pixels() {
        let sun = Vec3::new(1.0, 2.0, 0.5);
        let [a, b] = [0.0, 0.777].map(|x| sun_view(Vec3::new(x, 2.0, 0.0), sun).cascades);
        for (a, b) in a.iter().zip(&b) {
            assert_eq!(a.pixel, b.pixel);
            let moved = (a.view.w_axis - b.view.w_axis) / a.pixel;
            assert!((moved.x - moved.x.round()).abs() < 0.02, "{moved}");
            assert!((moved.y - moved.y.round()).abs() < 0.02, "{moved}");
        }
    }

    #[test]
    fn a_light_in_the_middle_has_no_direction() {
        let camera = (&Mat4::IDENTITY, &Mat4::IDENTITY);
        assert!(SunView::new(Vec3::ZERO, 1.0, camera, 60.0, 1024).is_none());
    }

    #[test]
    fn a_spot_sees_its_cone() {
        let position = Vec3::new(2.0, 5.0, -1.0);
        let spot = LightView::spot(position, Vec3::NEG_Y, 0.5, 10.0, 1024).unwrap();
        let middle = spot.matrix().project_point3(position - Vec3::Y * 4.0);
        assert!(middle.truncate().abs_diff_eq(glam::Vec2::splat(0.5), 1e-4));
        assert!((0.0..1.0).contains(&middle.z));
        // the edge of the cone is the edge of the map
        let edge = position + Vec3::new(4.0 * 0.5f32.tan(), -4.0, 0.0);
        let edge = spot.matrix().project_point3(edge).truncate() - 0.5;
        assert!((edge.abs().max_element() - 0.5).abs() < 1e-3);
        assert!(LightView::spot(position, Vec3::NEG_Y, 0.5, 0.1, 1024).is_none());
    }
}

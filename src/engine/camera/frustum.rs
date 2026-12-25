use glam::{Mat4, Vec3, Vec4};

/// A box in the world that is not turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldBox {
    pub center: Vec3,
    /// From the center to a corner.
    pub half: Vec3,
}

impl WorldBox {
    /// The box around a turned box. `low` and `high` are the corners before `matrix`.
    pub fn new([low, high]: [Vec3; 2], matrix: &Mat4) -> Self {
        let half = (high - low) / 2.0;
        Self {
            center: matrix.transform_point3((low + high) / 2.0),
            half: matrix.x_axis.truncate().abs() * half.x
                + matrix.y_axis.truncate().abs() * half.y
                + matrix.z_axis.truncate().abs() * half.z,
        }
    }

    pub fn is_finite(&self) -> bool {
        self.center.is_finite() && self.half.is_finite()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sight {
    Outside,
    Partly,
    Inside,
}

/// The part of the world that a camera sees, between six planes.
pub struct Frustum {
    planes: [Vec4; 6],
}

impl Frustum {
    pub fn new(view_projection: Mat4) -> Self {
        let [x, y, z, w] = [0, 1, 2, 3].map(|row| view_projection.row(row));
        Self { planes: [w + x, w - x, w + y, w - y, w + z, w - z] }
    }

    /// Also what is behind the start of the view, for the light: it is still in the way.
    pub fn without_near(mut self) -> Self {
        self.planes[4] = Vec4::W;
        self
    }

    pub fn look(&self, WorldBox { center, half }: WorldBox) -> Sight {
        let mut sight = Sight::Inside;
        for plane in self.planes {
            let normal = plane.truncate();
            let distance = normal.dot(center) + plane.w;
            let size = normal.abs().dot(half);
            if distance + size < 0.0 {
                return Sight::Outside;
            }
            if distance - size < 0.0 {
                sight = Sight::Partly;
            }
        }
        sight
    }
}

#[cfg(test)]
mod tests {
    use glam::camera::rh::proj::opengl;

    use super::*;

    #[test]
    fn sees_only_what_is_in_front() {
        let projection = opengl::perspective(90f32.to_radians(), 1.0, 0.1, 100.0);
        let frustum = Frustum::new(projection);
        let look = |x: f32, z: f32, scale: f32| {
            let place = Mat4::from_translation(Vec3::new(x, 0.0, z));
            let matrix = place * Mat4::from_scale(Vec3::splat(scale));
            frustum.look(WorldBox::new([Vec3::splat(-0.5), Vec3::splat(0.5)], &matrix))
        };
        assert_eq!(look(0.0, -5.0, 1.0), Sight::Inside);
        assert_eq!(look(0.0, 5.0, 1.0), Sight::Outside);
        assert_eq!(look(0.0, -150.0, 1.0), Sight::Outside);
        // the middle is outside, but not all of it
        assert_eq!(look(5.4, -5.0, 1.0), Sight::Partly);
        assert_eq!(look(7.0, -5.0, 1.0), Sight::Outside);
        // the camera is inside
        assert_eq!(look(0.0, 5.0, 20.0), Sight::Partly);
    }
}

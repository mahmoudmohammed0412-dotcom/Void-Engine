use std::collections::HashMap;

use glam::{IVec3, Vec2, Vec3};

use super::Geometry;

/// Models often have vertices at 0, where a rounding error must not decide the cell:
/// that would leave a crack.
const SHIFT: f32 = 0.37;

/// The vertices of one new vertex, added up.
#[derive(Default)]
struct Sum {
    uv: Vec2,
    color: Vec3,
    normal: Vec3,
    count: f32,
}

/// The side that a normal points to most: 0 to 5.
fn side_of(normal: Vec3) -> usize {
    let axis = normal.abs().max_position();
    axis * 2 + usize::from(normal[axis] < 0.0)
}

/// Joins all vertices that are in the same cube of `cell` size. The surface stays closed,
/// and no vertex moves further than the diagonal of that cube.
pub(crate) fn simplify(geometry: &Geometry, cell: f32) -> Geometry {
    let mut places: HashMap<IVec3, usize> = HashMap::new();
    let mut positions: Vec<(Vec3, f32)> = Vec::new();
    // sharp edges and the seams of a texture need several vertices at the same place
    let mut corners: HashMap<(usize, usize, [i32; 2]), u32> = HashMap::new();
    let mut sums: Vec<(usize, Sum)> = Vec::new();

    let mut new_index = Vec::with_capacity(geometry.vertex.len());
    for (index, &vertex) in geometry.vertex.iter().enumerate() {
        let (uv, normal) = (geometry.uv[index], geometry.normal[index]);
        let place =
            *places.entry((vertex / cell + SHIFT).floor().as_ivec3()).or_insert_with(|| {
                positions.push((Vec3::ZERO, 0.0));
                positions.len() - 1
            });
        positions[place].0 += vertex;
        positions[place].1 += 1.0;

        let part_of_texture = (uv * 4.0).floor().as_ivec2().to_array();
        let corner =
            *corners.entry((place, side_of(normal), part_of_texture)).or_insert_with(|| {
                sums.push((place, Sum::default()));
                sums.len() as u32 - 1
            });
        let sum = &mut sums[corner as usize].1;
        sum.uv += uv;
        sum.color += geometry.color[index];
        sum.normal += normal;
        sum.count += 1.0;
        new_index.push(corner);
    }

    let mut simple = Geometry::default();
    for (place, sum) in &sums {
        let (position, count) = positions[*place];
        simple.push(
            position / count,
            sum.normal.normalize_or(Vec3::Y),
            sum.uv / sum.count,
            sum.color / sum.count,
        );
    }
    for triangle in geometry.index.as_chunks::<3>().0 {
        let triangle = triangle.map(|index| new_index[index as usize]);
        let [a, b, c] = triangle.map(|index| sums[index as usize].0);
        // the others became a line or a point
        if a != b && b != c && a != c {
            simple.index.extend(triangle);
        }
    }
    simple
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{IGeo, SphereGeo};

    #[test]
    fn far_models_have_fewer_triangles_and_the_same_shape() {
        let sphere = SphereGeo::new(1.0, 100, 100).build();
        let simple = simplify(&sphere, 0.1);
        assert!(simple.index.len() * 5 < sphere.index.len(), "{}", simple.index.len());
        assert!(!simple.index.is_empty());
        for (vertex, normal) in simple.vertex.iter().zip(&simple.normal) {
            assert!((vertex.length() - 1.0).abs() < 0.1);
            assert!(vertex.normalize().dot(*normal) > 0.8);
        }
    }

    #[test]
    fn the_surface_stays_closed() {
        let simple = simplify(&SphereGeo::new(1.0, 40, 40).build(), 0.25);
        let key = |index: u32| simple.vertex[index as usize].to_array().map(f32::to_bits);
        let mut edges: HashMap<_, i32> = HashMap::new();
        for &[a, b, c] in simple.index.as_chunks::<3>().0 {
            for (from, to) in [(a, b), (b, c), (c, a)] {
                *edges.entry((key(from), key(to))).or_default() += 1;
                *edges.entry((key(to), key(from))).or_default() -= 1;
            }
        }
        // each edge has a triangle on both sides
        assert!(edges.values().all(|count| *count == 0));
    }
}

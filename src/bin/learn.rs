//! A triangle exercise, without the engine (Java: Learn).

#[derive(Clone, Copy, Debug, PartialEq)]
struct Vertex {
    x: f64,
    y: f64,
}

impl Vertex {
    const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    fn distance(self, other: Self) -> f64 {
        (other.x - self.x).hypot(other.y - self.y)
    }
}

const EPSILON: f64 = 1e-9;

/// Twice the signed area: positive when a, b, c turn counter-clockwise.
fn cross(a: Vertex, b: Vertex, c: Vertex) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

/// -1, 0 or 1. 0 when the points are on one line.
fn orientation(a: Vertex, b: Vertex, c: Vertex) -> i32 {
    let cross = cross(a, b, c);
    if cross.abs() < EPSILON { 0 } else { cross.signum() as i32 }
}

/// For a point that is on the same line as the segment.
fn is_between(start: Vertex, point: Vertex, end: Vertex) -> bool {
    point.x <= start.x.max(end.x)
        && point.x >= start.x.min(end.x)
        && point.y <= start.y.max(end.y)
        && point.y >= start.y.min(end.y)
}

fn segments_intersect(a1: Vertex, a2: Vertex, b1: Vertex, b2: Vertex) -> bool {
    let o1 = orientation(a1, a2, b1);
    let o2 = orientation(a1, a2, b2);
    let o3 = orientation(b1, b2, a1);
    let o4 = orientation(b1, b2, a2);
    (o1 != o2 && o3 != o4)
        || (o1 == 0 && is_between(a1, b1, a2))
        || (o2 == 0 && is_between(a1, b2, a2))
        || (o3 == 0 && is_between(b1, a1, b2))
        || (o4 == 0 && is_between(b1, a2, b2))
}

struct Triangle2D([Vertex; 3]);

impl Triangle2D {
    fn sides(&self) -> [(Vertex, Vertex); 3] {
        let [a, b, c] = self.0;
        [(a, b), (b, c), (c, a)]
    }

    fn perimeter(&self) -> f64 {
        self.sides().iter().map(|(a, b)| a.distance(*b)).sum()
    }

    fn area(&self) -> f64 {
        let [a, b, c] = self.0;
        cross(a, b, c).abs() / 2.0
    }

    /// The 3 triangles made with the point have the same total area only when it is inside.
    fn contains(&self, point: Vertex) -> bool {
        let area: f64 = self.sides().iter().map(|&(a, b)| cross(a, b, point).abs() / 2.0).sum();
        (area - self.area()).abs() < EPSILON
    }

    fn contains_triangle(&self, other: &Self) -> bool {
        other.0.iter().all(|&point| self.contains(point))
    }

    fn overlaps(&self, other: &Self) -> bool {
        other.0.iter().any(|&point| self.contains(point))
            || self.0.iter().any(|&point| other.contains(point))
            || self.sides().iter().any(|&(a1, a2)| {
                other.sides().iter().any(|&(b1, b2)| segments_intersect(a1, a2, b1, b2))
            })
    }
}

fn main() {
    let big = Triangle2D([Vertex::new(0.0, 5.0), Vertex::new(5.0, 0.0), Vertex::new(-5.0, 0.0)]);
    let small = Triangle2D([Vertex::new(0.0, 1.0), Vertex::new(1.0, 0.0), Vertex::new(-1.0, 0.0)]);
    println!("contains: {}", big.contains_triangle(&small));
    println!("overlaps: {}", big.overlaps(&small));
    println!("area: {}, perimeter: {:.3}", big.area(), big.perimeter());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlap_and_contains() {
        let a = Triangle2D([Vertex::new(0.0, 0.0), Vertex::new(4.0, 0.0), Vertex::new(0.0, 4.0)]);
        let b = Triangle2D([Vertex::new(1.0, 1.0), Vertex::new(5.0, 1.0), Vertex::new(1.0, 5.0)]);
        let far = Triangle2D([Vertex::new(9.0, 9.0), Vertex::new(9.5, 9.0), Vertex::new(9.0, 9.5)]);
        assert!(a.overlaps(&b) && !a.contains_triangle(&b));
        assert!(!a.overlaps(&far));
        assert!(a.contains(Vertex::new(0.1, 0.2)) && !a.contains(Vertex::new(-0.1, 0.2)));
        assert_eq!(a.area(), 8.0);
    }
}

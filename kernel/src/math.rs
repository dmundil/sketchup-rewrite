//! Vektoren und kleine Hilfen für 3D-Geometrie.

use std::ops::{Add, Mul, Neg, Sub};

/// Toleranz für Vergleiche von Längen (in Modelleinheiten).
pub const EPS: f64 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub const ZERO: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
    pub const X: Vec3 = Vec3 { x: 1.0, y: 0.0, z: 0.0 };
    pub const Y: Vec3 = Vec3 { x: 0.0, y: 1.0, z: 0.0 };
    pub const Z: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };

    pub fn new(x: f64, y: f64, z: f64) -> Vec3 {
        Vec3 { x, y, z }
    }

    pub fn dot(self, o: Vec3) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    pub fn cross(self, o: Vec3) -> Vec3 {
        Vec3::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }

    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    pub fn distance(self, o: Vec3) -> f64 {
        (self - o).length()
    }

    /// Einheitsvektor; der Nullvektor bleibt der Nullvektor.
    pub fn normalized(self) -> Vec3 {
        let l = self.length();
        if l < EPS { Vec3::ZERO } else { self * (1.0 / l) }
    }

    pub fn near(self, o: Vec3, tolerance: f64) -> bool {
        self.distance(o) <= tolerance
    }

    /// Dreht den Punkt um die Achse `axis` durch `origin` um `degrees` (Rodrigues).
    pub fn rotated(self, origin: Vec3, axis: Vec3, degrees: f64) -> Vec3 {
        let k = axis.normalized();
        let (s, c) = (degrees.to_radians().sin(), degrees.to_radians().cos());
        let v = self - origin;
        let r = v * c + k.cross(v) * s + k * (k.dot(v) * (1.0 - c));
        origin + r
    }
}

impl Add for Vec3 {
    type Output = Vec3;
    fn add(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl Sub for Vec3 {
    type Output = Vec3;
    fn sub(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl Mul<f64> for Vec3 {
    type Output = Vec3;
    fn mul(self, k: f64) -> Vec3 {
        Vec3::new(self.x * k, self.y * k, self.z * k)
    }
}

impl Neg for Vec3 {
    type Output = Vec3;
    fn neg(self) -> Vec3 {
        Vec3::new(-self.x, -self.y, -self.z)
    }
}

/// Aufeinanderfolgende Paare einer geschlossenen Schleife: (0,1), (1,2), …, (n-1,0).
pub fn ring<T: Copy>(items: &[T]) -> impl Iterator<Item = (T, T)> + '_ {
    let n = items.len();
    (0..n).map(move |i| (items[i], items[(i + 1) % n]))
}

/// Normale eines Polygons nach Newell; robust auch für nicht konvexe Polygone.
pub fn newell_normal(points: &[Vec3]) -> Vec3 {
    let mut n = Vec3::ZERO;
    for (a, b) in ring(points) {
        n.x += (a.y - b.y) * (a.z + b.z);
        n.y += (a.z - b.z) * (a.x + b.x);
        n.z += (a.x - b.x) * (a.y + b.y);
    }
    n.normalized()
}

/// Liegen alle Punkte in einer Ebene?
pub fn coplanar(points: &[Vec3], tolerance: f64) -> bool {
    if points.len() < 4 {
        return true;
    }
    let n = newell_normal(points);
    if n.length() < EPS {
        return false;
    }
    let base = points[0];
    for p in points {
        if (*p - base).dot(n).abs() > tolerance {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cross_of_axes() {
        assert_eq!(Vec3::X.cross(Vec3::Y), Vec3::Z);
    }

    #[test]
    fn rotation_quarter_turn() {
        let p = Vec3::X.rotated(Vec3::ZERO, Vec3::Z, 90.0);
        assert!(p.near(Vec3::Y, 1e-12));
    }

    #[test]
    fn square_normal_points_up() {
        let sq = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        ];
        assert!(newell_normal(&sq).near(Vec3::Z, 1e-12));
        assert!(coplanar(&sq, 1e-9));
    }
}

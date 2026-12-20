//! Kamera mit Orbit, Schwenken und Zoom, und die Projektion auf den Bildschirm.

use crate::math::{Ray, Vec3};

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    /// Der Punkt, um den die Kamera kreist.
    pub target: Vec3,
    /// Abstand vom Ziel.
    pub distance: f64,
    /// Drehung um die z-Achse, in Grad (0 = Blick in +y-Richtung).
    pub yaw: f64,
    /// Neigung über der Grundebene, in Grad.
    pub pitch: f64,
    /// Vertikaler Öffnungswinkel, in Grad.
    pub fov: f64,
}

/// Ein Punkt auf dem Bildschirm, mit seiner Tiefe vor der Kamera.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenPoint {
    pub x: f64,
    pub y: f64,
    pub depth: f64,
}

impl Default for Camera {
    fn default() -> Camera {
        Camera {
            target: Vec3::ZERO,
            distance: 20.0,
            yaw: -35.0,
            pitch: 30.0,
            fov: 35.0,
        }
    }
}

impl Camera {
    pub fn eye(&self) -> Vec3 {
        let (yaw, pitch) = (self.yaw.to_radians(), self.pitch.to_radians());
        let back = Vec3::new(-yaw.sin() * pitch.cos(), -yaw.cos() * pitch.cos(), pitch.sin());
        self.target + back * self.distance
    }

    /// Blickrichtung, rechts und oben, als Einheitsvektoren.
    pub fn basis(&self) -> (Vec3, Vec3, Vec3) {
        let forward = (self.target - self.eye()).normalized();
        let mut right = forward.cross(Vec3::Z).normalized();
        if right.length() < 0.5 {
            right = Vec3::X;
        }
        let up = right.cross(forward);
        (forward, right, up)
    }

    /// Orbit: um das Ziel kreisen.
    pub fn orbit(&mut self, yaw: f64, pitch: f64) {
        self.yaw = (self.yaw + yaw) % 360.0;
        self.pitch = (self.pitch + pitch).clamp(-89.0, 89.0);
    }

    /// Schwenken: Kamera und Ziel parallel zur Bildebene verschieben.
    pub fn pan(&mut self, right: f64, up: f64) {
        let (_, r, u) = self.basis();
        self.target = self.target + r * right + u * up;
    }

    /// Zoom: ein Faktor über 1 rückt näher heran.
    pub fn zoom(&mut self, factor: f64) {
        if factor > 0.0 {
            self.distance = (self.distance / factor).max(1e-3);
        }
    }

    /// Alles zeigen: die Box `lo`–`hi` füllt das Bild.
    pub fn zoom_extents(&mut self, lo: Vec3, hi: Vec3) {
        self.target = (lo + hi) * 0.5;
        let radius = (hi - lo).length() * 0.5;
        let half = (self.fov * 0.5).to_radians();
        self.distance = (radius / half.sin()).max(1.0) * 1.05;
    }

    /// Der Sehstrahl durch das Pixel (`x`, `y`): Ursprung im Auge, Richtung normiert.
    pub fn ray(&self, x: f64, y: f64, width: f64, height: f64) -> Ray {
        let (forward, right, up) = self.basis();
        let focal = (height * 0.5) / (self.fov * 0.5).to_radians().tan();
        let dx = (x - width * 0.5) / focal;
        let dy = (height * 0.5 - y) / focal;
        Ray {
            origin: self.eye(),
            dir: (forward + right * dx + up * dy).normalized(),
        }
    }

    /// Projiziert einen Punkt auf ein Bild von `width` × `height` Pixeln.
    /// Punkte hinter der Kamera ergeben `None`.
    pub fn project(&self, p: Vec3, width: f64, height: f64) -> Option<ScreenPoint> {
        let (forward, right, up) = self.basis();
        let d = p - self.eye();
        let z = d.dot(forward);
        if z < 1e-3 {
            return None;
        }
        let focal = (height * 0.5) / (self.fov * 0.5).to_radians().tan();
        Some(ScreenPoint {
            x: width * 0.5 + focal * d.dot(right) / z,
            y: height * 0.5 - focal * d.dot(up) / z,
            depth: z,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_is_in_the_middle_of_the_image() {
        let c = Camera::default();
        let s = c.project(c.target, 800.0, 600.0).unwrap();
        assert!((s.x - 400.0).abs() < 1e-9 && (s.y - 300.0).abs() < 1e-9);
    }

    #[test]
    fn orbit_keeps_the_distance() {
        let mut c = Camera::default();
        c.orbit(90.0, 20.0);
        assert!((c.eye().distance(c.target) - c.distance).abs() < 1e-9);
        c.orbit(0.0, 500.0);
        assert_eq!(c.pitch, 89.0);
    }

    #[test]
    fn a_ray_through_a_projected_point_hits_it() {
        let c = Camera::default();
        let p = Vec3::new(1.0, 2.0, 0.5);
        let s = c.project(p, 800.0, 600.0).unwrap();
        let r = c.ray(s.x, s.y, 800.0, 600.0);
        let (q, gap) = r.closest_to_line(p, Vec3::X);
        assert!(gap < 1e-9 && q.near(p, 1e-9));
    }

    #[test]
    fn zoom_moves_closer() {
        let mut c = Camera::default();
        c.zoom(2.0);
        assert!((c.distance - 10.0).abs() < 1e-12);
    }

    #[test]
    fn up_points_up_on_screen() {
        let c = Camera::default();
        let low = c.project(Vec3::ZERO, 800.0, 600.0).unwrap();
        let high = c.project(Vec3::Z, 800.0, 600.0).unwrap();
        assert!(high.y < low.y);
    }
}

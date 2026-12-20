//! Auswählen und Einrasten mit der Maus.
//!
//! Wie in gängigen Modellierern rastet der Zeiger an Endpunkten, Mittelpunkten,
//! Kanten, Flächen und an den Achsrichtungen ein, damit man ohne Zahlen exakt
//! zeichnen kann.

use crate::camera::Camera;
use crate::math::{Ray, Vec3};
use crate::model::{EdgeId, FaceId, Model, VertexId};

/// Fangradius in Pixeln für Punkte und Kanten.
pub const SNAP_PIXELS: f64 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SnapKind {
    Endpoint,
    Midpoint,
    /// Parallel zu einer Achse (0 = x, 1 = y, 2 = z) vom Startpunkt aus.
    Axis(usize),
    OnEdge,
    OnFace,
    /// Auf der Zeichenebene (Grundebene oder Ebene der Startfläche).
    OnPlane,
}

impl SnapKind {
    pub fn label(&self) -> &'static str {
        match self {
            SnapKind::Endpoint => "Endpunkt",
            SnapKind::Midpoint => "Mittelpunkt",
            SnapKind::Axis(0) => "Auf roter Achse",
            SnapKind::Axis(1) => "Auf grüner Achse",
            SnapKind::Axis(_) => "Auf blauer Achse",
            SnapKind::OnEdge => "Auf Kante",
            SnapKind::OnFace => "Auf Fläche",
            SnapKind::OnPlane => "Auf Ebene",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snap {
    pub point: Vec3,
    pub kind: SnapKind,
    pub vertex: Option<VertexId>,
    pub edge: Option<EdgeId>,
    pub face: Option<FaceId>,
}

/// Was unter dem Zeiger liegt: Fenstergröße und Zeigerposition in Pixeln.
#[derive(Clone, Copy, Debug)]
pub struct Pointer<'a> {
    pub camera: &'a Camera,
    pub width: f64,
    pub height: f64,
    pub x: f64,
    pub y: f64,
}

impl Pointer<'_> {
    pub fn ray(&self) -> Ray {
        self.camera.ray(self.x, self.y, self.width, self.height)
    }

    /// Abstand eines Modellpunkts vom Zeiger in Pixeln (unendlich, wenn hinter der Kamera).
    pub fn pixels_to(&self, p: Vec3) -> f64 {
        match self.camera.project(p, self.width, self.height) {
            Some(s) => ((s.x - self.x).powi(2) + (s.y - self.y).powi(2)).sqrt(),
            None => f64::INFINITY,
        }
    }

    /// Pixelabstand zur projizierten Strecke a–b.
    fn pixels_to_segment(&self, a: Vec3, b: Vec3) -> f64 {
        let (sa, sb) = match (
            self.camera.project(a, self.width, self.height),
            self.camera.project(b, self.width, self.height),
        ) {
            (Some(sa), Some(sb)) => (sa, sb),
            _ => return f64::INFINITY,
        };
        let (dx, dy) = (sb.x - sa.x, sb.y - sa.y);
        let len2 = dx * dx + dy * dy;
        let t = if len2 < 1e-12 {
            0.0
        } else {
            (((self.x - sa.x) * dx + (self.y - sa.y) * dy) / len2).clamp(0.0, 1.0)
        };
        let (px, py) = (sa.x + dx * t, sa.y + dy * t);
        ((px - self.x).powi(2) + (py - self.y).powi(2)).sqrt()
    }
}

/// Die vorderste Fläche unter dem Zeiger, mit dem getroffenen Punkt.
pub fn pick_face(model: &Model, ray: Ray) -> Option<(FaceId, Vec3)> {
    let mut best: Option<(FaceId, Vec3, f64)> = None;
    for f in model.face_ids() {
        let n = model.face_normal(f);
        let base = model.face_points(f)[0];
        let t = match ray.hit_plane(base, n) {
            Some(t) => t,
            None => continue,
        };
        if best.is_some_and(|(_, _, bt)| bt <= t) {
            continue;
        }
        let p = ray.at(t);
        if model.inside_face(f, p, n) {
            best = Some((f, p, t));
        }
    }
    best.map(|(f, p, _)| (f, p))
}

/// Liegt `p` hinter einer Fläche, vom Auge aus gesehen (also verdeckt)?
fn hidden(model: &Model, eye: Vec3, p: Vec3) -> bool {
    let to = p - eye;
    let distance = to.length();
    if distance < 1e-12 {
        return false;
    }
    let ray = Ray {
        origin: eye,
        dir: to * (1.0 / distance),
    };
    match pick_face(model, ray) {
        Some((_, hit)) => hit.distance(eye) < distance * (1.0 - 1e-7) - 1e-9,
        None => false,
    }
}

/// Die sichtbare Kante unter dem Zeiger (in Pixeln gemessen), mit dem nächsten Punkt auf ihr.
pub fn pick_edge(model: &Model, pointer: &Pointer) -> Option<(EdgeId, Vec3)> {
    let ray = pointer.ray();
    let mut best: Option<(EdgeId, Vec3, f64)> = None;
    for e in model.edge_ids() {
        let edge = match model.edge(e) {
            Some(edge) => edge,
            None => continue,
        };
        let (a, b) = (model.vertices[edge.a], model.vertices[edge.b]);
        let d = pointer.pixels_to_segment(a, b);
        if d > SNAP_PIXELS * 0.6 || best.is_some_and(|(_, _, bd)| bd <= d) {
            continue;
        }
        let (q, _) = ray.closest_to_line(a, b - a);
        let ab = b - a;
        let t = ((q - a).dot(ab) / ab.dot(ab)).clamp(0.0, 1.0);
        let p = a + ab * t;
        if hidden(model, ray.origin, p) {
            continue;
        }
        best = Some((e, p, d));
    }
    best.map(|(e, p, _)| (e, p))
}

/// Schnittpunkt der Geraden `p + s·dir` mit der Strecke a–b, falls sie sich treffen.
fn crossing(p: Vec3, dir: Vec3, a: Vec3, b: Vec3) -> Option<Vec3> {
    let e = b - a;
    let n = dir.cross(e);
    let nn = n.dot(n);
    if nn < 1e-18 {
        return None;
    }
    let w = a - p;
    if w.dot(n).abs() > 1e-9 * (1.0 + w.length()) * nn.sqrt() {
        return None; // windschief
    }
    let t = w.cross(dir).dot(n) / nn;
    if !(-1e-9..=1.0 + 1e-9).contains(&t) {
        return None;
    }
    Some(a + e * t)
}

/// Rastet den Zeiger ein. `from` ist der letzte gesetzte Punkt (für die
/// Achsrichtungen), `plane` die Zeichenebene als (Punkt, Normale); ohne
/// Angabe ist das die Grundebene z = 0.
pub fn snap(model: &Model, pointer: &Pointer, from: Option<Vec3>, plane: Option<(Vec3, Vec3)>) -> Snap {
    let ray = pointer.ray();
    let none = |point, kind| Snap {
        point,
        kind,
        vertex: None,
        edge: None,
        face: None,
    };

    // 1. Endpunkte
    let mut best: Option<(VertexId, f64)> = None;
    for v in model.used_vertices() {
        let d = pointer.pixels_to(model.vertices[v]);
        if d <= SNAP_PIXELS && !hidden(model, ray.origin, model.vertices[v]) && !best.is_some_and(|(_, bd)| bd <= d) {
            best = Some((v, d));
        }
    }
    if let Some((v, _)) = best {
        return Snap {
            vertex: Some(v),
            ..none(model.vertices[v], SnapKind::Endpoint)
        };
    }

    // 2. Mittelpunkte
    for e in model.edge_ids() {
        if let Some(edge) = model.edge(e) {
            let mid = (model.vertices[edge.a] + model.vertices[edge.b]) * 0.5;
            if pointer.pixels_to(mid) <= SNAP_PIXELS * 0.8 && !hidden(model, ray.origin, mid) {
                return Snap {
                    edge: Some(e),
                    ..none(mid, SnapKind::Midpoint)
                };
            }
        }
    }

    // 3. Achsrichtungen vom letzten Punkt aus
    if let Some(start) = from {
        let mut best: Option<(usize, Vec3, f64)> = None;
        for (i, axis) in [Vec3::X, Vec3::Y, Vec3::Z].into_iter().enumerate() {
            let (q, _) = ray.closest_to_line(start, axis);
            if q.near(start, 1e-9) {
                continue;
            }
            let d = pointer.pixels_to(q);
            if d <= SNAP_PIXELS && !best.is_some_and(|(_, _, bd)| bd <= d) {
                best = Some((i, q, d));
            }
        }
        if let Some((i, q, _)) = best {
            // Kreuzt die Achse eine Kante nahe dem Zeiger, dann genau dort einrasten.
            let axis = [Vec3::X, Vec3::Y, Vec3::Z][i];
            let mut exact = q;
            let mut nearest = SNAP_PIXELS;
            for e in model.edge_ids() {
                if let Some(edge) = model.edge(e) {
                    let (a, b) = (model.vertices[edge.a], model.vertices[edge.b]);
                    if let Some(x) = crossing(start, axis, a, b) {
                        let d = pointer.pixels_to(x);
                        if d < nearest && !hidden(model, ray.origin, x) {
                            nearest = d;
                            exact = x;
                        }
                    }
                }
            }
            return none(exact, SnapKind::Axis(i));
        }
    }

    // 4. Kanten
    if let Some((e, p)) = pick_edge(model, pointer) {
        return Snap {
            edge: Some(e),
            ..none(p, SnapKind::OnEdge)
        };
    }

    // 5. Flächen
    let face = pick_face(model, ray);
    if plane.is_none()
        && let Some((f, p)) = face
    {
        return Snap {
            face: Some(f),
            ..none(p, SnapKind::OnFace)
        };
    }

    // 6. Zeichenebene
    let (origin, normal) = plane.unwrap_or((Vec3::ZERO, Vec3::Z));
    match ray.hit_plane(origin, normal) {
        Some(t) => Snap {
            face: face.map(|(f, _)| f),
            ..none(ray.at(t), SnapKind::OnPlane)
        },
        None => none(ray.at(pointer.camera.distance), SnapKind::OnPlane),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxed() -> (Model, Camera) {
        let mut m = Model::new();
        let f = m
            .rectangle(Vec3::ZERO, Vec3::new(2.0, 0.0, 0.0), Vec3::new(0.0, 2.0, 0.0))
            .unwrap();
        m.push_pull(f, 2.0).unwrap();
        let mut c = Camera::default();
        let (lo, hi) = m.bounds().unwrap();
        c.zoom_extents(lo, hi);
        (m, c)
    }

    fn at<'a>(c: &'a Camera, p: Vec3) -> Pointer<'a> {
        let s = c.project(p, 800.0, 600.0).unwrap();
        Pointer {
            camera: c,
            width: 800.0,
            height: 600.0,
            x: s.x,
            y: s.y,
        }
    }

    #[test]
    fn snaps_to_a_corner() {
        let (m, c) = boxed();
        let s = snap(&m, &at(&c, Vec3::new(2.0, 0.0, 2.0)), None, None);
        assert_eq!(s.kind, SnapKind::Endpoint);
        assert!(s.point.near(Vec3::new(2.0, 0.0, 2.0), 1e-9));
    }

    #[test]
    fn snaps_to_the_middle_of_an_edge() {
        let (m, c) = boxed();
        let s = snap(&m, &at(&c, Vec3::new(1.0, 0.0, 2.0)), None, None);
        assert_eq!(s.kind, SnapKind::Midpoint);
    }

    #[test]
    fn picks_the_top_face() {
        let (m, c) = boxed();
        let s = snap(&m, &at(&c, Vec3::new(0.7, 1.3, 2.0)), None, None);
        assert_eq!(s.kind, SnapKind::OnFace);
        assert!(s.point.near(Vec3::new(0.7, 1.3, 2.0), 1e-6));
        assert_eq!(m.face_normal(s.face.unwrap()), Vec3::Z);
    }

    #[test]
    fn falls_back_to_the_ground() {
        let (m, c) = boxed();
        let s = snap(&m, &at(&c, Vec3::new(4.0, -3.0, 0.0)), None, None);
        assert_eq!(s.kind, SnapKind::OnPlane);
        assert!(s.point.near(Vec3::new(4.0, -3.0, 0.0), 1e-6));
    }

    #[test]
    fn an_axis_meeting_an_edge_snaps_exactly() {
        let (m, c) = boxed();
        // Von der Mitte der vorderen oberen Kante entlang y: trifft die hintere Kante bei y = 2.
        let start = Vec3::new(0.7, 0.0, 2.0);
        let near = c.project(Vec3::new(0.7, 1.995, 2.0), 800.0, 600.0).unwrap();
        let p = Pointer {
            camera: &c,
            width: 800.0,
            height: 600.0,
            x: near.x,
            y: near.y,
        };
        let s = snap(&m, &p, Some(start), None);
        assert_eq!(s.kind, SnapKind::Axis(1));
        assert!(s.point.near(Vec3::new(0.7, 2.0, 2.0), 1e-9), "{:?}", s.point);
    }

    #[test]
    fn hidden_corners_do_not_snap() {
        let (m, c) = boxed();
        // Die hintere untere Ecke liegt hinter dem Kasten.
        let hidden_corner = Vec3::new(0.0, 2.0, 0.0);
        let s = snap(&m, &at(&c, hidden_corner), None, None);
        assert_ne!(s.kind, SnapKind::Endpoint);
    }

    #[test]
    fn locks_to_the_blue_axis() {
        let m = Model::new();
        let c = Camera::default();
        let start = Vec3::new(1.0, 1.0, 0.0);
        let s = snap(&m, &at(&c, Vec3::new(1.0, 1.0, 3.0)), Some(start), None);
        assert_eq!(s.kind, SnapKind::Axis(2));
        assert!(s.point.near(Vec3::new(1.0, 1.0, 3.0), 1e-6));
    }
}

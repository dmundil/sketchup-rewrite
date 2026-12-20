//! Die Maus-Werkzeuge. Diese Datei kennt keine Fensterbibliothek: sie bekommt
//! Zeigerpositionen und Klicks und verändert die Sitzung. So lässt sie sich
//! ohne Bildschirm testen.

use kernel::math::Vec3;
use kernel::model::{EdgeId, FaceId, Model, VertexId};
use kernel::pick::{Pointer, Snap, SnapKind, pick_edge, pick_face, snap};
use kernel::script::Session;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKind {
    Select,
    Line,
    Rectangle,
    Circle,
    PushPull,
    Move,
    Erase,
    Measure,
    Orbit,
    Pan,
}

impl ToolKind {
    pub const ALL: [ToolKind; 10] = [
        ToolKind::Select,
        ToolKind::Line,
        ToolKind::Rectangle,
        ToolKind::Circle,
        ToolKind::PushPull,
        ToolKind::Move,
        ToolKind::Erase,
        ToolKind::Measure,
        ToolKind::Orbit,
        ToolKind::Pan,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            ToolKind::Select => "Auswahl",
            ToolKind::Line => "Linie",
            ToolKind::Rectangle => "Rechteck",
            ToolKind::Circle => "Kreis",
            ToolKind::PushPull => "Drücken/Ziehen",
            ToolKind::Move => "Verschieben",
            ToolKind::Erase => "Radiergummi",
            ToolKind::Measure => "Maßband",
            ToolKind::Orbit => "Orbit",
            ToolKind::Pan => "Schwenken",
        }
    }

    /// Tastenkürzel (Leertaste für Auswahl).
    pub fn key(&self) -> char {
        match self {
            ToolKind::Select => ' ',
            ToolKind::Line => 'L',
            ToolKind::Rectangle => 'R',
            ToolKind::Circle => 'C',
            ToolKind::PushPull => 'P',
            ToolKind::Move => 'M',
            ToolKind::Erase => 'E',
            ToolKind::Measure => 'T',
            ToolKind::Orbit => 'O',
            ToolKind::Pan => 'H',
        }
    }

    pub fn hint(&self) -> &'static str {
        match self {
            ToolKind::Select => "Fläche oder Kante anklicken, Umschalt fügt hinzu. Entf löscht.",
            ToolKind::Line => "Startpunkt anklicken, dann weitere Punkte. Länge eintippen + Enter. Esc beendet.",
            ToolKind::Rectangle => "Erste Ecke anklicken, dann die gegenüberliegende. Maße als „4;3“ eintippen.",
            ToolKind::Circle => "Mittelpunkt anklicken, dann den Radius. Radius eintippen + Enter.",
            ToolKind::PushPull => "Fläche anklicken, Maus bewegen, erneut klicken. Abstand eintippen + Enter.",
            ToolKind::Move => "Objekt oder Auswahl greifen, Ziel anklicken. Abstand eintippen + Enter.",
            ToolKind::Erase => "Kante oder Fläche anklicken, um sie zu löschen.",
            ToolKind::Measure => "Zwei Punkte anklicken, um den Abstand zu messen.",
            ToolKind::Orbit => "Ziehen, um die Ansicht zu drehen (auch mittlere Maustaste).",
            ToolKind::Pan => "Ziehen, um die Ansicht zu verschieben (auch Umschalt + mittlere Maustaste).",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selected {
    Face(FaceId),
    Edge(EdgeId),
}

/// Zustand des laufenden Werkzeugs zwischen zwei Klicks.
#[derive(Clone, Debug, PartialEq)]
enum Step {
    Idle,
    /// Linie, Maßband: der letzte Punkt.
    From(Vec3),
    /// Rechteck, Kreis: erster Punkt und die Ebene (Normale).
    OnPlane(Vec3, Vec3),
    /// Drücken/Ziehen: Fläche, Griffpunkt und Normale.
    Pulling(FaceId, Vec3, Vec3),
    /// Verschieben: die bewegten Punkte und der Griffpunkt.
    Moving(Vec<VertexId>, Vec3),
}

pub struct Editor {
    pub session: Session,
    pub tool: ToolKind,
    pub selection: Vec<Selected>,
    /// Wo der Zeiger gerade einrastet.
    pub snap: Option<Snap>,
    /// Startpunkt für Achsen-Hilfslinien.
    pub anchor: Option<Vec3>,
    /// Fläche bzw. Kante unter dem Zeiger, zum Hervorheben.
    pub hover_face: Option<FaceId>,
    pub hover_edge: Option<EdgeId>,
    /// Vorschau eines Modells während einer Operation.
    pub preview: Option<Model>,
    /// Gummiband-Linien der laufenden Operation.
    pub guides: Vec<(Vec3, Vec3)>,
    /// Meldung für die Statuszeile.
    pub status: String,
    /// Der Wert, den die laufende Operation gerade hätte (für die Maßeingabe).
    pub value: String,
    step: Step,
}

impl Default for Editor {
    fn default() -> Editor {
        Editor::new()
    }
}

impl Editor {
    pub fn new() -> Editor {
        Editor {
            session: Session::new(),
            tool: ToolKind::Select,
            selection: Vec::new(),
            snap: None,
            anchor: None,
            hover_face: None,
            hover_edge: None,
            preview: None,
            guides: Vec::new(),
            status: ToolKind::Select.hint().to_string(),
            value: String::new(),
            step: Step::Idle,
        }
    }

    pub fn model(&self) -> &Model {
        self.preview.as_ref().unwrap_or(&self.session.model)
    }

    pub fn busy(&self) -> bool {
        self.step != Step::Idle
    }

    pub fn set_tool(&mut self, tool: ToolKind) {
        self.cancel();
        self.tool = tool;
        self.status = tool.hint().to_string();
    }

    /// Esc: bricht die laufende Operation ab.
    pub fn cancel(&mut self) {
        self.step = Step::Idle;
        self.preview = None;
        self.guides.clear();
        self.anchor = None;
        self.value.clear();
    }

    pub fn undo(&mut self) {
        self.cancel();
        self.selection.clear();
        self.status = if self.session.undo() {
            "Rückgängig".into()
        } else {
            "Nichts rückgängig zu machen".into()
        };
    }

    pub fn redo(&mut self) {
        self.cancel();
        self.selection.clear();
        self.status = if self.session.redo() {
            "Wiederhergestellt".into()
        } else {
            "Nichts wiederherzustellen".into()
        };
    }

    /// Ersetzt das Modell, z. B. nach dem Öffnen einer Datei.
    pub fn replace_model(&mut self, model: Model) {
        self.cancel();
        self.selection.clear();
        self.session.checkpoint();
        self.session.model = model;
        self.session.fit();
    }

    /// Entf: löscht die Auswahl.
    pub fn delete_selection(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        self.session.checkpoint();
        let model = &mut self.session.model;
        for s in &self.selection {
            match *s {
                Selected::Edge(e) => {
                    model.erase_edge(e);
                }
                Selected::Face(f) => {
                    model.erase_face(f);
                }
            }
        }
        self.status = format!("{} Elemente gelöscht", self.selection.len());
        self.selection.clear();
    }

    // ----- Zeiger -----------------------------------------------------------

    /// Der Zeiger hat sich bewegt: Einrasten, Vorschau und Gummiband erneuern.
    pub fn hover(&mut self, pointer: &Pointer) {
        let model = &self.session.model;
        self.hover_face = None;
        self.hover_edge = None;
        self.guides.clear();
        self.preview = None;
        self.anchor = None;
        match self.step.clone() {
            Step::Idle => {
                match self.tool {
                    ToolKind::Select | ToolKind::Erase | ToolKind::Move => {
                        self.hover_edge = pick_edge(model, pointer).map(|(e, _)| e);
                        if self.hover_edge.is_none() {
                            self.hover_face = pick_face(model, pointer.ray()).map(|(f, _)| f);
                        }
                    }
                    ToolKind::PushPull => {
                        self.hover_face = pick_face(model, pointer.ray()).map(|(f, _)| f);
                    }
                    _ => {}
                }
                self.snap = match self.tool {
                    ToolKind::Line | ToolKind::Rectangle | ToolKind::Circle | ToolKind::Measure | ToolKind::Move => {
                        Some(snap(model, pointer, None, None))
                    }
                    _ => None,
                };
                if let Some(s) = self.snap {
                    self.hover_face = self.hover_face.or(s.face);
                }
            }
            Step::From(start) => {
                let s = snap(model, pointer, Some(start), None);
                self.snap = Some(s);
                self.anchor = Some(start);
                self.guides.push((start, s.point));
                self.value = number(start.distance(s.point));
                let what = if self.tool == ToolKind::Measure {
                    "Abstand"
                } else {
                    "Länge"
                };
                self.status = format!("{} {}  ({})", what, self.value, s.kind.label());
            }
            Step::OnPlane(origin, normal) => {
                let s = snap(model, pointer, Some(origin), Some((origin, normal)));
                let p = onto_plane(s.point, origin, normal);
                self.snap = Some(Snap { point: p, ..s });
                self.anchor = Some(origin);
                if self.tool == ToolKind::Rectangle {
                    let (u, v) = plane_axes(normal);
                    let d = p - origin;
                    let (w, h) = (d.dot(u), d.dot(v));
                    let c = [origin, origin + u * w, origin + u * w + v * h, origin + v * h];
                    for i in 0..4 {
                        self.guides.push((c[i], c[(i + 1) % 4]));
                    }
                    self.value = format!("{};{}", number(w.abs()), number(h.abs()));
                    self.status = format!("Rechteck {} × {}", number(w.abs()), number(h.abs()));
                } else {
                    let r = origin.distance(p);
                    let (u, v) = plane_axes(normal);
                    let segments = 48;
                    for i in 0..segments {
                        let a = std::f64::consts::TAU * i as f64 / segments as f64;
                        let b = std::f64::consts::TAU * (i + 1) as f64 / segments as f64;
                        self.guides.push((
                            origin + (u * a.cos() + v * a.sin()) * r,
                            origin + (u * b.cos() + v * b.sin()) * r,
                        ));
                    }
                    self.guides.push((origin, p));
                    self.value = number(r);
                    self.status = format!("Radius {}", self.value);
                }
            }
            Step::Pulling(f, grab, normal) => {
                let (q, _) = pointer.ray().closest_to_line(grab, normal);
                let d = (q - grab).dot(normal);
                self.preview_push_pull(f, d);
                self.guides.push((grab, grab + normal * d));
            }
            Step::Moving(ids, grab) => {
                let s = snap(model, pointer, Some(grab), Some((grab, Vec3::Z)));
                self.snap = Some(s);
                self.anchor = Some(grab);
                self.preview_move(&ids, s.point - grab);
                self.guides.push((grab, s.point));
            }
        }
        if !self.busy() && self.tool != ToolKind::Measure {
            self.value.clear();
        }
    }

    /// Ein Linksklick an der Zeigerposition.
    pub fn click(&mut self, pointer: &Pointer, add_to_selection: bool) {
        self.hover(pointer);
        match self.tool {
            ToolKind::Select => {
                let picked = match (self.hover_edge, self.hover_face) {
                    (Some(e), _) => Some(Selected::Edge(e)),
                    (None, Some(f)) => Some(Selected::Face(f)),
                    _ => None,
                };
                if !add_to_selection {
                    self.selection.clear();
                }
                if let Some(p) = picked {
                    if let Some(i) = self.selection.iter().position(|s| *s == p) {
                        self.selection.remove(i);
                    } else {
                        self.selection.push(p);
                    }
                }
                self.status = format!("{} ausgewählt", self.selection.len());
            }
            ToolKind::Erase => {
                if let Some(e) = self.hover_edge {
                    self.session.checkpoint();
                    self.session.model.erase_edge(e);
                    self.status = "Kante gelöscht".into();
                } else if let Some(f) = self.hover_face {
                    self.session.checkpoint();
                    self.session.model.erase_face(f);
                    self.status = "Fläche gelöscht".into();
                }
                self.selection.clear();
            }
            ToolKind::Line => {
                let p = self.snap_point();
                match self.step {
                    Step::From(start) => self.finish_line(start, p),
                    _ => self.step = Step::From(p),
                }
            }
            ToolKind::Measure => {
                let p = self.snap_point();
                match self.step {
                    Step::From(start) => {
                        self.status = format!("Abstand {}", number(start.distance(p)));
                        self.step = Step::Idle;
                    }
                    _ => self.step = Step::From(p),
                }
            }
            ToolKind::Rectangle | ToolKind::Circle => match self.step {
                Step::OnPlane(origin, normal) => {
                    let p = self.snap_point();
                    if self.tool == ToolKind::Rectangle {
                        let (u, v) = plane_axes(normal);
                        let d = p - origin;
                        self.finish_rectangle(origin, normal, d.dot(u), d.dot(v));
                    } else {
                        self.finish_circle(origin, normal, origin.distance(p));
                    }
                }
                _ => {
                    let s = self
                        .snap
                        .unwrap_or_else(|| snap(&self.session.model, pointer, None, None));
                    let normal = match (s.kind, s.face) {
                        (SnapKind::OnFace, Some(f)) => self.session.model.face_normal(f),
                        _ => Vec3::Z,
                    };
                    self.step = Step::OnPlane(s.point, normal);
                }
            },
            ToolKind::PushPull => match self.step {
                Step::Pulling(f, grab, normal) => {
                    let (q, _) = pointer.ray().closest_to_line(grab, normal);
                    self.finish_push_pull(f, (q - grab).dot(normal));
                }
                _ => {
                    if let Some((f, p)) = pick_face(&self.session.model, pointer.ray()) {
                        self.step = Step::Pulling(f, p, self.session.model.face_normal(f));
                    }
                }
            },
            ToolKind::Move => match self.step.clone() {
                Step::Moving(ids, grab) => {
                    let p = self.snap_point();
                    self.finish_move(&ids, p - grab);
                }
                _ => {
                    let ids = self.grab_vertices();
                    if !ids.is_empty() {
                        self.step = Step::Moving(ids, self.snap_point());
                    }
                }
            },
            ToolKind::Orbit | ToolKind::Pan => {}
        }
        self.hover(pointer);
    }

    /// Enter in der Maßeingabe: setzt die laufende Operation auf genau diesen Wert.
    pub fn enter_value(&mut self, text: &str) {
        let numbers: Vec<f64> = text
            .split([';', ' ', 'x', '×'])
            .filter(|w| !w.trim().is_empty())
            .filter_map(|w| w.trim().replace(',', ".").parse::<f64>().ok())
            .collect();
        let first = match numbers.first() {
            Some(&x) => x,
            None => {
                self.status = format!("Keine Zahl: {}", text);
                return;
            }
        };
        match self.step.clone() {
            Step::From(start) if self.tool == ToolKind::Line => {
                let dir = self.direction_from(start);
                self.finish_line(start, start + dir * first);
            }
            Step::OnPlane(origin, normal) if self.tool == ToolKind::Rectangle => {
                let second = numbers.get(1).copied().unwrap_or(first);
                let (u, v) = plane_axes(normal);
                let d = self.snap.map(|s| s.point - origin).unwrap_or(u + v);
                let sw = if d.dot(u) < 0.0 { -1.0 } else { 1.0 };
                let sh = if d.dot(v) < 0.0 { -1.0 } else { 1.0 };
                self.finish_rectangle(origin, normal, first * sw, second * sh);
            }
            Step::OnPlane(origin, normal) => self.finish_circle(origin, normal, first),
            Step::Pulling(f, grab, normal) => {
                let current = self.guides.first().map(|(a, b)| (*b - *a).dot(normal)).unwrap_or(1.0);
                let _ = grab;
                self.finish_push_pull(f, if current < 0.0 { -first } else { first });
            }
            Step::Moving(ids, grab) => {
                let dir = self.direction_from(grab);
                self.finish_move(&ids, dir * first);
            }
            _ => self.status = "Keine Operation, die einen Wert erwartet".into(),
        }
    }

    // ----- Abschluss der Operationen ----------------------------------------

    fn finish_line(&mut self, start: Vec3, end: Vec3) {
        if start.near(end, 1e-9) {
            return;
        }
        self.session.checkpoint();
        let made = self.session.model.draw_line(start, end);
        self.preview = None;
        if made.is_empty() {
            self.step = Step::From(end);
            self.status = format!("Linie {}", number(start.distance(end)));
        } else {
            self.session.last_face = made.last().copied();
            self.step = Step::Idle;
            self.status = "Fläche geschlossen".into();
        }
    }

    fn finish_rectangle(&mut self, origin: Vec3, normal: Vec3, w: f64, h: f64) {
        self.cancel();
        if w.abs() < 1e-9 || h.abs() < 1e-9 {
            self.status = "Rechteck ohne Fläche".into();
            return;
        }
        let (u, v) = plane_axes(normal);
        self.session.checkpoint();
        let f = self.session.model.rectangle(origin, u * w, v * h);
        self.session.last_face = f.or(self.session.last_face);
        self.status = format!("Rechteck {} × {}", number(w.abs()), number(h.abs()));
    }

    fn finish_circle(&mut self, center: Vec3, normal: Vec3, radius: f64) {
        self.cancel();
        if radius < 1e-9 {
            return;
        }
        self.session.checkpoint();
        let f = self.session.model.circle(center, normal, radius, 24);
        self.session.last_face = f.or(self.session.last_face);
        self.status = format!("Kreis, Radius {}", number(radius));
    }

    fn finish_push_pull(&mut self, f: FaceId, d: f64) {
        self.cancel();
        if d.abs() < 1e-9 {
            return;
        }
        self.session.checkpoint();
        match self.session.model.push_pull(f, d) {
            Ok(top) => {
                self.session.last_face = Some(top);
                self.selection.clear();
                self.status = format!("Gezogen um {}", number(d));
            }
            Err(e) => {
                self.session.undo();
                self.status = e;
            }
        }
    }

    fn finish_move(&mut self, ids: &[VertexId], delta: Vec3) {
        self.cancel();
        if delta.length() < 1e-12 {
            return;
        }
        self.session.checkpoint();
        self.session.model.move_vertices(ids, delta);
        self.status = format!("Verschoben um {}", number(delta.length()));
    }

    // ----- Hilfen -----------------------------------------------------------

    fn preview_push_pull(&mut self, f: FaceId, d: f64) {
        let mut model = self.session.model.clone();
        if d.abs() > 1e-9 && model.push_pull(f, d).is_ok() {
            self.preview = Some(model);
        }
        self.value = number(d.abs());
        self.status = format!("Abstand {}", number(d));
    }

    fn preview_move(&mut self, ids: &[VertexId], delta: Vec3) {
        let mut model = self.session.model.clone();
        model.move_vertices(ids, delta);
        self.preview = Some(model);
        self.value = number(delta.length());
        self.status = format!("Abstand {}", self.value);
    }

    fn snap_point(&self) -> Vec3 {
        self.snap.map(|s| s.point).unwrap_or(Vec3::ZERO)
    }

    /// Richtung vom Startpunkt zum Zeiger, oder x, wenn der Zeiger dort steht.
    fn direction_from(&self, start: Vec3) -> Vec3 {
        let d = (self.snap_point() - start).normalized();
        if d.length() < 0.5 { Vec3::X } else { d }
    }

    /// Was das Verschieben-Werkzeug greift: die Auswahl oder was unter dem Zeiger liegt.
    fn grab_vertices(&self) -> Vec<VertexId> {
        let model = &self.session.model;
        let mut ids = Vec::new();
        if !self.selection.is_empty() {
            for s in &self.selection {
                match *s {
                    Selected::Face(f) => ids.extend(model.face_vertices(f)),
                    Selected::Edge(e) => {
                        if let Some(edge) = model.edge(e) {
                            ids.extend([edge.a, edge.b]);
                        }
                    }
                }
            }
            return ids;
        }
        if let Some(v) = self.snap.and_then(|s| s.vertex) {
            return vec![v];
        }
        if let Some(e) = self.hover_edge.and_then(|e| model.edge(e)) {
            return vec![e.a, e.b];
        }
        if let Some(f) = self.hover_face {
            return model.face_vertices(f);
        }
        ids
    }

    // ----- Kamera -------------------------------------------------------------

    /// Ziehen mit der Orbit-Funktion, Bewegung in Pixeln.
    pub fn orbit_by(&mut self, dx: f64, dy: f64) {
        self.session.camera.orbit(-dx * 0.4, dy * 0.4);
    }

    /// Ziehen mit der Schwenken-Funktion, Bewegung in Pixeln.
    pub fn pan_by(&mut self, dx: f64, dy: f64, height: f64) {
        let c = &mut self.session.camera;
        let per_pixel = 2.0 * c.distance * (c.fov * 0.5).to_radians().tan() / height;
        c.pan(-dx * per_pixel, dy * per_pixel);
    }

    /// Zoomt auf den Punkt unter dem Zeiger zu (Faktor > 1: näher).
    pub fn zoom_at(&mut self, pointer: &Pointer, factor: f64) {
        let ray = pointer.ray();
        let target = match pick_face(&self.session.model, ray) {
            Some((_, p)) => p,
            None => match ray.hit_plane(Vec3::ZERO, Vec3::Z) {
                Some(t) if t < self.session.camera.distance * 4.0 => ray.at(t),
                _ => self.session.camera.target,
            },
        };
        let c = &mut self.session.camera;
        c.target = c.target + (target - c.target) * (1.0 - 1.0 / factor);
        c.zoom(factor);
    }
}

/// Zwei Achsen in der Ebene mit Normale `n`: waagrechte Ebenen nutzen x und y.
pub fn plane_axes(n: Vec3) -> (Vec3, Vec3) {
    let n = n.normalized();
    let u = if n.z.abs() > 0.9 {
        Vec3::X
    } else {
        Vec3::Z.cross(n).normalized()
    };
    let u = (u - n * u.dot(n)).normalized();
    (u, n.cross(u))
}

fn onto_plane(p: Vec3, origin: Vec3, n: Vec3) -> Vec3 {
    p - n * (p - origin).dot(n)
}

/// Zahl für Anzeige und Maßeingabe: bis zu drei Nachkommastellen.
pub fn number(x: f64) -> String {
    let r = (x * 1000.0).round() / 1000.0;
    if r == 0.0 { "0".into() } else { format!("{}", r) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kernel::camera::Camera;

    const W: f64 = 800.0;
    const H: f64 = 600.0;

    fn pointer_at(c: &Camera, p: Vec3) -> Pointer<'_> {
        let s = c.project(p, W, H).expect("vor der Kamera");
        Pointer {
            camera: c,
            width: W,
            height: H,
            x: s.x,
            y: s.y,
        }
    }

    /// Klickt auf einen Modellpunkt, mit der Kamera des Editors.
    fn click(ed: &mut Editor, p: Vec3) {
        let c = ed.session.camera;
        ed.click(&pointer_at(&c, p), false);
    }

    fn hover(ed: &mut Editor, p: Vec3) {
        let c = ed.session.camera;
        ed.hover(&pointer_at(&c, p));
    }

    #[test]
    fn draw_a_rectangle_and_pull_it_up() {
        let mut ed = Editor::new();
        ed.set_tool(ToolKind::Rectangle);
        click(&mut ed, Vec3::ZERO);
        hover(&mut ed, Vec3::new(3.0, 2.0, 0.0));
        ed.enter_value("4;3");
        assert_eq!(ed.session.model.face_count(), 1);
        assert!((ed.session.model.face_area(0) - 12.0).abs() < 1e-9);

        ed.set_tool(ToolKind::PushPull);
        click(&mut ed, Vec3::new(2.0, 1.5, 0.0));
        hover(&mut ed, Vec3::new(2.0, 1.5, 1.0));
        assert!(ed.preview.is_some(), "Vorschau beim Ziehen");
        ed.enter_value("2,5");
        assert!((ed.session.model.volume() - 30.0).abs() < 1e-9);
        assert!(ed.preview.is_none());
    }

    #[test]
    fn lines_snap_together_into_a_face() {
        let mut ed = Editor::new();
        ed.set_tool(ToolKind::Line);
        click(&mut ed, Vec3::ZERO);
        click(&mut ed, Vec3::new(2.0, 0.0, 0.0));
        click(&mut ed, Vec3::new(2.0, 2.0, 0.0));
        click(&mut ed, Vec3::new(0.05, 0.05, 0.0)); // rastet am Startpunkt ein
        assert_eq!(ed.session.model.face_count(), 1);
        assert!(!ed.busy(), "geschlossene Fläche beendet den Linienzug");
    }

    #[test]
    fn typed_length_follows_the_mouse_direction() {
        let mut ed = Editor::new();
        ed.set_tool(ToolKind::Line);
        click(&mut ed, Vec3::ZERO);
        hover(&mut ed, Vec3::new(0.0, 0.0, 1.0)); // rastet auf der blauen Achse ein
        assert_eq!(ed.snap.unwrap().kind, SnapKind::Axis(2));
        ed.enter_value("3");
        let e = ed.session.model.edge(0).unwrap();
        assert!(ed.session.model.vertices[e.b].near(Vec3::new(0.0, 0.0, 3.0), 1e-9));
    }

    #[test]
    fn move_a_face_up_and_undo() {
        let mut ed = Editor::new();
        ed.session
            .model
            .rectangle(Vec3::ZERO, Vec3::new(2.0, 0.0, 0.0), Vec3::new(0.0, 2.0, 0.0));
        let top = ed.session.model.push_pull(0, 1.0).unwrap();
        ed.selection.push(Selected::Face(top));
        ed.set_tool(ToolKind::Move);
        click(&mut ed, Vec3::new(1.0, 1.0, 1.0));
        hover(&mut ed, Vec3::new(1.0, 1.0, 2.0));
        ed.enter_value("1");
        assert!((ed.session.model.volume() - 8.0).abs() < 1e-9);
        ed.undo();
        assert!((ed.session.model.volume() - 4.0).abs() < 1e-9);
    }

    #[test]
    fn erase_and_delete() {
        let mut ed = Editor::new();
        ed.session
            .model
            .rectangle(Vec3::ZERO, Vec3::new(2.0, 0.0, 0.0), Vec3::new(0.0, 2.0, 0.0));
        ed.set_tool(ToolKind::Select);
        click(&mut ed, Vec3::new(1.0, 1.0, 0.0));
        assert_eq!(ed.selection, vec![Selected::Face(0)]);
        ed.delete_selection();
        assert_eq!(ed.session.model.face_count(), 0);
        ed.set_tool(ToolKind::Erase);
        click(&mut ed, Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(ed.session.model.edge_count(), 3);
    }

    #[test]
    fn circle_on_the_side_of_a_box() {
        let mut ed = Editor::new();
        ed.session
            .model
            .rectangle(Vec3::ZERO, Vec3::new(4.0, 0.0, 0.0), Vec3::new(0.0, 4.0, 0.0));
        ed.session.model.push_pull(0, 4.0).unwrap();
        ed.session.fit();
        ed.set_tool(ToolKind::Circle);
        click(&mut ed, Vec3::new(2.0, 0.0, 2.0)); // Mitte der Vorderseite (y = 0)
        ed.enter_value("1");
        let f = ed.session.last_face.unwrap();
        assert!(ed.session.model.face_normal(f).near(-Vec3::Y, 1e-9));
        // Den Kreis als Loch hineindrücken
        ed.set_tool(ToolKind::PushPull);
        click(&mut ed, Vec3::new(2.0, 0.0, 2.0));
        hover(&mut ed, Vec3::new(2.0, 0.5, 2.0)); // in den Kasten hinein
        ed.enter_value("1");
        let hole = 12.0 * (std::f64::consts::TAU / 24.0).sin(); // Fläche des 24-Ecks
        assert!(
            (ed.session.model.volume() - (64.0 - hole)).abs() < 1e-9,
            "{}",
            ed.session.model.volume()
        );
    }

    #[test]
    fn measure_reports_the_distance() {
        let mut ed = Editor::new();
        ed.set_tool(ToolKind::Measure);
        click(&mut ed, Vec3::ZERO);
        click(&mut ed, Vec3::new(3.0, 0.0, 0.0));
        assert!(ed.status.contains("Abstand 3"), "{}", ed.status);
    }

    #[test]
    fn plane_axes_are_orthonormal() {
        for n in [Vec3::Z, -Vec3::Y, Vec3::X, Vec3::new(1.0, 1.0, 0.3)] {
            let (u, v) = plane_axes(n);
            assert!(u.dot(v).abs() < 1e-12 && u.dot(n).abs() < 1e-12 && (u.length() - 1.0).abs() < 1e-12);
        }
    }
}

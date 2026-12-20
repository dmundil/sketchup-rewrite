//! Befehlssprache: jede Zeile ist ein Werkzeug oder eine Kamerabewegung.
//! Eine Skriptdatei ist damit zugleich das Speicherformat eines Modells.
//!
//! Die Sitzung liest und schreibt keine Dateien selbst; das übernimmt der
//! Aufrufer über `Files`, damit der Kern frei von Ein- und Ausgabe bleibt.

use crate::camera::Camera;
use crate::math::{Vec3, ring};
use crate::model::{FaceId, Model};
use crate::obj::{export_obj, import_obj};
use crate::render::render_svg;

pub trait Files {
    fn read(&mut self, path: &str) -> Result<String, String>;
    fn write(&mut self, path: &str, contents: &str) -> Result<(), String>;
}

pub const HELP: &str = "Befehle (Zahlen in Modelleinheiten, Winkel in Grad):
  line x1 y1 z1 x2 y2 z2 [x y z ...]     Linienzug; geschlossene Schleifen werden Flächen
  rect x y breite tiefe [z]              Rechteck in der Grundebene
  rect3 ox oy oz ux uy uz vx vy vz       Rechteck mit Ecke o und Seiten u, v
  circle x y z radius [segmente] [nx ny nz]
  pushpull FLÄCHE abstand                Drücken/Ziehen
  move AUSWAHL dx dy dz                  Verschieben
  copy AUSWAHL dx dy dz                  Kopie verschieben
  rotate AUSWAHL ox oy oz ax ay az grad  Drehen um eine Achse
  scale AUSWAHL ox oy oz f [fy fz]       Skalieren um einen Punkt
  erase AUSWAHL                          Löschen (Fläche, Kante oder alles)
  flip FLÄCHE                            Vorder- und Rückseite tauschen
  measure x1 y1 z1 x2 y2 z2              Abstand messen
  area FLÄCHE                            Flächeninhalt
  info                                   Zahlen zum Modell
  orbit dgier dneigung | pan dx dy | zoom faktor | fit
  view iso|top|front|back|left|right
  undo | redo
  render datei.svg [breite höhe]         Bild speichern
  export datei.obj | import datei.obj
FLÄCHE: last (zuletzt erzeugt), #N (Nummer) oder at x y z (Fläche unter dem Punkt)
AUSWAHL: eine FLÄCHE, edge N, edge at x y z oder all";

enum Selection {
    Face(FaceId),
    Edge(usize),
    All,
}

pub struct Session {
    pub model: Model,
    pub camera: Camera,
    pub last_face: Option<FaceId>,
    history: Vec<Model>,
    future: Vec<Model>,
}

impl Default for Session {
    fn default() -> Session {
        Session::new()
    }
}

impl Session {
    pub fn new() -> Session {
        Session {
            model: Model::new(),
            camera: Camera::default(),
            last_face: None,
            history: Vec::new(),
            future: Vec::new(),
        }
    }

    /// Führt ein ganzes Skript aus und hält beim ersten Fehler an.
    pub fn run_script<F: Files>(&mut self, text: &str, files: &mut F) -> Result<Vec<String>, String> {
        let mut out = Vec::new();
        let mut number = 0;
        for line in text.lines() {
            number += 1;
            match self.run_line(line, files) {
                Ok(Some(message)) => out.push(message),
                Ok(None) => {}
                Err(e) => return Err(format!("Zeile {}: {}", number, e)),
            }
        }
        Ok(out)
    }

    /// Führt eine Zeile aus. Gibt eine Meldung zurück, wenn es etwas zu sagen gibt.
    pub fn run_line<F: Files>(&mut self, line: &str, files: &mut F) -> Result<Option<String>, String> {
        let text = match line.find('#') {
            // `#` am Zeilenanfang oder nach Leerraum beginnt einen Kommentar; `#3` ist eine Nummer.
            Some(i) if i == 0 || line[..i].ends_with(' ') && !starts_number(&line[i + 1..]) => &line[..i],
            _ => line,
        };
        let words: Vec<&str> = text.split_whitespace().collect();
        if words.is_empty() {
            return Ok(None);
        }
        let mut args = Args {
            words: &words[1..],
            at: 0,
        };
        let command = words[0];
        if changes_model(command) {
            self.checkpoint();
        }
        let result = self.dispatch(command, &mut args, files);
        if result.is_ok() && args.at < args.words.len() {
            return Err(format!("{}: zu viele Angaben", command));
        }
        if result.is_err()
            && changes_model(command)
            && let Some(previous) = self.history.pop()
        {
            self.model = previous;
        }
        result
    }

    fn dispatch<F: Files>(&mut self, command: &str, a: &mut Args, files: &mut F) -> Result<Option<String>, String> {
        match command {
            "help" => Ok(Some(HELP.to_string())),
            "line" => {
                let mut points = vec![a.point()?, a.point()?];
                while a.has_more() {
                    points.push(a.point()?);
                }
                let made = self.model.draw_polyline(&points);
                self.remember(made.last().copied());
                Ok(made_message(&made))
            }
            "rect" => {
                let (x, y, w, d) = (a.number()?, a.number()?, a.number()?, a.number()?);
                let z = if a.has_more() { a.number()? } else { 0.0 };
                let f = self
                    .model
                    .rectangle(Vec3::new(x, y, z), Vec3::new(w, 0.0, 0.0), Vec3::new(0.0, d, 0.0));
                self.remember(f);
                Ok(made_message(&f.into_iter().collect::<Vec<FaceId>>()))
            }
            "rect3" => {
                let (o, u, v) = (a.point()?, a.point()?, a.point()?);
                let f = self.model.rectangle(o, u, v);
                self.remember(f);
                Ok(made_message(&f.into_iter().collect::<Vec<FaceId>>()))
            }
            "circle" => {
                let center = a.point()?;
                let radius = a.number()?;
                let segments = if a.has_more() { a.number()? as usize } else { 24 };
                let normal = if a.has_more() { a.point()? } else { Vec3::Z };
                let f = self.model.circle(center, normal, radius, segments);
                self.remember(f);
                Ok(made_message(&f.into_iter().collect::<Vec<FaceId>>()))
            }
            "pushpull" => {
                let f = self.face(a)?;
                let d = a.number()?;
                let top = self.model.push_pull(f, d)?;
                self.last_face = Some(top);
                Ok(Some(format!("Fläche #{}", top)))
            }
            "move" | "copy" => {
                let s = self.selection(a)?;
                let delta = a.point()?;
                let ids = if command == "copy" {
                    self.duplicate(&s)
                } else {
                    self.vertices_of(&s)
                };
                self.model.move_vertices(&ids, delta);
                Ok(None)
            }
            "rotate" => {
                let s = self.selection(a)?;
                let (origin, axis, degrees) = (a.point()?, a.point()?, a.number()?);
                let ids = self.vertices_of(&s);
                self.model.rotate_vertices(&ids, origin, axis, degrees);
                Ok(None)
            }
            "scale" => {
                let s = self.selection(a)?;
                let origin = a.point()?;
                let fx = a.number()?;
                let factor = if a.has_more() {
                    Vec3::new(fx, a.number()?, a.number()?)
                } else {
                    Vec3::new(fx, fx, fx)
                };
                let ids = self.vertices_of(&s);
                self.model.scale_vertices(&ids, origin, factor);
                Ok(None)
            }
            "erase" => {
                match self.selection(a)? {
                    Selection::Face(f) => {
                        self.model.erase_face(f);
                    }
                    Selection::Edge(e) => {
                        if !self.model.erase_edge(e) {
                            return Err(format!("Kante {} gibt es nicht", e));
                        }
                    }
                    Selection::All => self.model = Model::new(),
                }
                Ok(None)
            }
            "flip" => {
                let f = self.face(a)?;
                self.model.reverse_face(f);
                Ok(None)
            }
            "measure" => {
                let (p, q) = (a.point()?, a.point()?);
                Ok(Some(format!("Abstand {}", round(p.distance(q)))))
            }
            "area" => {
                let f = self.face(a)?;
                Ok(Some(format!("Fläche #{}: {}", f, round(self.model.face_area(f)))))
            }
            "info" => Ok(Some(self.info())),
            "orbit" => {
                let (yaw, pitch) = (a.number()?, a.number()?);
                self.camera.orbit(yaw, pitch);
                Ok(None)
            }
            "pan" => {
                let (x, y) = (a.number()?, a.number()?);
                self.camera.pan(x, y);
                Ok(None)
            }
            "zoom" => {
                self.camera.zoom(a.number()?);
                Ok(None)
            }
            "fit" => {
                self.fit();
                Ok(None)
            }
            "view" => {
                let (yaw, pitch) = match a.word()? {
                    "iso" => (-35.0, 30.0),
                    "top" => (0.0, 89.0),
                    "front" => (0.0, 0.0),
                    "back" => (180.0, 0.0),
                    "left" => (90.0, 0.0),
                    "right" => (-90.0, 0.0),
                    other => return Err(format!("unbekannte Ansicht: {}", other)),
                };
                self.camera.yaw = yaw;
                self.camera.pitch = pitch;
                self.fit();
                Ok(None)
            }
            "undo" => {
                if self.undo() {
                    Ok(None)
                } else {
                    Err("nichts rückgängig zu machen".to_string())
                }
            }
            "redo" => {
                if self.redo() {
                    Ok(None)
                } else {
                    Err("nichts wiederherzustellen".to_string())
                }
            }
            "render" => {
                let path = a.word()?;
                let (w, h) = if a.has_more() {
                    (a.number()? as u32, a.number()? as u32)
                } else {
                    (1024, 768)
                };
                files.write(path, &render_svg(&self.model, &self.camera, w, h))?;
                Ok(Some(format!("{} geschrieben", path)))
            }
            "export" => {
                let path = a.word()?;
                files.write(path, &export_obj(&self.model))?;
                Ok(Some(format!("{} geschrieben", path)))
            }
            "import" => {
                let path = a.word()?;
                let text = files.read(path)?;
                let faces = import_obj(&text, &mut self.model)?;
                Ok(Some(format!("{} Flächen gelesen", faces)))
            }
            other => Err(format!("unbekannter Befehl: {} (help zeigt alle)", other)),
        }
    }

    /// Merkt sich den jetzigen Stand für `undo`. Vor jeder Änderung aufrufen.
    pub fn checkpoint(&mut self) {
        self.history.push(self.model.clone());
        self.future.clear();
    }

    /// Nimmt die letzte Änderung zurück.
    pub fn undo(&mut self) -> bool {
        match self.history.pop() {
            Some(previous) => {
                self.future.push(std::mem::replace(&mut self.model, previous));
                true
            }
            None => false,
        }
    }

    /// Stellt die zuletzt zurückgenommene Änderung wieder her.
    pub fn redo(&mut self) -> bool {
        match self.future.pop() {
            Some(next) => {
                self.history.push(std::mem::replace(&mut self.model, next));
                true
            }
            None => false,
        }
    }

    pub fn fit(&mut self) {
        if let Some((lo, hi)) = self.model.bounds() {
            self.camera.zoom_extents(lo, hi);
        }
    }

    fn remember(&mut self, f: Option<FaceId>) {
        if f.is_some() {
            self.last_face = f;
        }
    }

    fn info(&self) -> String {
        let mut text = format!(
            "{} Flächen, {} Kanten, {} Punkte",
            self.model.face_count(),
            self.model.edge_count(),
            self.model.used_vertices().len()
        );
        if let Some((lo, hi)) = self.model.bounds() {
            let size = hi - lo;
            text.push_str(&format!(
                ", Größe {} × {} × {}",
                round(size.x),
                round(size.y),
                round(size.z)
            ));
        }
        text.push_str(&format!(", Volumen {}", round(self.model.volume())));
        text
    }

    fn face(&self, a: &mut Args) -> Result<FaceId, String> {
        match self.selection(a)? {
            Selection::Face(f) => Ok(f),
            _ => Err("hier wird eine Fläche erwartet".to_string()),
        }
    }

    fn selection(&self, a: &mut Args) -> Result<Selection, String> {
        let word = a.word()?;
        let s = if word == "last" {
            match self.last_face {
                Some(f) => Selection::Face(f),
                None => return Err("es gibt noch keine Fläche".to_string()),
            }
        } else if word == "all" {
            Selection::All
        } else if word == "edge" {
            if a.peek() == Some("at") {
                a.word()?;
                let p = a.point()?;
                match self.model.edge_at(p) {
                    Some(e) => Selection::Edge(e),
                    None => return Err(format!("keine Kante bei {} {} {}", p.x, p.y, p.z)),
                }
            } else {
                let e = a.number()? as usize;
                if self.model.edge(e).is_none() {
                    return Err(format!("Kante {} gibt es nicht", e));
                }
                Selection::Edge(e)
            }
        } else if word == "at" {
            let p = a.point()?;
            match self.model.face_at(p) {
                Some(f) => Selection::Face(f),
                None => return Err(format!("keine Fläche bei {} {} {}", p.x, p.y, p.z)),
            }
        } else if let Some(n) = word.strip_prefix('#') {
            match n.parse::<usize>() {
                Ok(f) => Selection::Face(f),
                Err(_) => return Err(format!("keine Flächennummer: {}", word)),
            }
        } else {
            return Err(format!("unbekannte Auswahl: {}", word));
        };
        if let Selection::Face(f) = s
            && self.model.face(f).is_none()
        {
            return Err(format!("Fläche #{} gibt es nicht", f));
        }
        Ok(s)
    }

    fn vertices_of(&self, s: &Selection) -> Vec<usize> {
        match s {
            Selection::Face(f) => self.model.face_vertices(*f),
            Selection::Edge(e) => match self.model.edge(*e) {
                Some(edge) => vec![edge.a, edge.b],
                None => Vec::new(),
            },
            Selection::All => self.model.used_vertices(),
        }
    }

    /// Kopiert die Auswahl als neue, unverbundene Geometrie; gibt deren Punkte zurück.
    fn duplicate(&mut self, s: &Selection) -> Vec<usize> {
        let source = self.model.clone();
        let faces: Vec<FaceId> = match s {
            Selection::Face(f) => vec![*f],
            Selection::All => source.face_ids(),
            Selection::Edge(_) => Vec::new(),
        };
        let mut map: Vec<Option<usize>> = vec![None; source.vertices.len()];
        let mut fresh = Vec::new();
        for f in faces {
            if let Some(face) = source.face(f) {
                let outer = self.copy_loop(&face.outer, &mut map, &mut fresh);
                let holes: Vec<Vec<usize>> = face
                    .holes
                    .iter()
                    .map(|h| self.copy_loop(h, &mut map, &mut fresh))
                    .collect();
                for h in &holes {
                    for (a, b) in ring(h) {
                        self.model.raw_edge(a, b);
                    }
                }
                let id = self.model.raw_face(outer);
                if let Some(Some(made)) = self.model.faces.get_mut(id) {
                    made.holes = holes;
                }
                self.last_face = Some(id);
            }
        }
        if let Selection::Edge(e) = s
            && let Some(edge) = source.edge(*e)
        {
            let l = self.copy_loop(&[edge.a, edge.b], &mut map, &mut fresh);
            self.model.raw_edge(l[0], l[1]);
        }
        fresh
    }

    fn copy_loop(&mut self, l: &[usize], map: &mut [Option<usize>], fresh: &mut Vec<usize>) -> Vec<usize> {
        let mut out = Vec::new();
        for v in l {
            let id = match map[*v] {
                Some(id) => id,
                None => {
                    self.model.vertices.push(self.model.vertices[*v]);
                    let id = self.model.vertices.len() - 1;
                    map[*v] = Some(id);
                    fresh.push(id);
                    id
                }
            };
            out.push(id);
        }
        out
    }
}

struct Args<'a> {
    words: &'a [&'a str],
    at: usize,
}

impl<'a> Args<'a> {
    fn has_more(&self) -> bool {
        self.at < self.words.len()
    }

    fn peek(&self) -> Option<&'a str> {
        if self.at < self.words.len() {
            Some(self.words[self.at])
        } else {
            None
        }
    }

    fn word(&mut self) -> Result<&'a str, String> {
        if self.at >= self.words.len() {
            return Err("zu wenige Angaben".to_string());
        }
        let w = self.words[self.at];
        self.at += 1;
        Ok(w)
    }

    fn number(&mut self) -> Result<f64, String> {
        let w = self.word()?;
        match w.parse::<f64>() {
            Ok(x) => Ok(x),
            Err(_) => Err(format!("keine Zahl: {}", w)),
        }
    }

    fn point(&mut self) -> Result<Vec3, String> {
        Ok(Vec3::new(self.number()?, self.number()?, self.number()?))
    }
}

fn changes_model(command: &str) -> bool {
    matches!(
        command,
        "line"
            | "rect"
            | "rect3"
            | "circle"
            | "pushpull"
            | "move"
            | "copy"
            | "rotate"
            | "scale"
            | "erase"
            | "flip"
            | "import"
    )
}

fn starts_number(text: &str) -> bool {
    match text.chars().next() {
        Some(c) => c.is_ascii_digit(),
        None => false,
    }
}

fn made_message(faces: &[FaceId]) -> Option<String> {
    faces.last().map(|f| format!("Fläche #{}", f))
}

/// Rundet für Meldungen auf sechs Nachkommastellen und lässt Nullen weg.
fn round(x: f64) -> String {
    let r = (x * 1e6).round() / 1e6;
    if r == 0.0 { "0".to_string() } else { format!("{}", r) }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Memory {
        written: Vec<(String, String)>,
    }

    impl Files for Memory {
        fn read(&mut self, path: &str) -> Result<String, String> {
            for (p, c) in &self.written {
                if p == path {
                    return Ok(c.clone());
                }
            }
            Err(format!("{} nicht gefunden", path))
        }
        fn write(&mut self, path: &str, contents: &str) -> Result<(), String> {
            self.written.push((path.to_string(), contents.to_string()));
            Ok(())
        }
    }

    fn run(script: &str) -> (Session, Memory, Vec<String>) {
        let mut s = Session::new();
        let mut files = Memory { written: Vec::new() };
        let out = s.run_script(script, &mut files).expect("Skript läuft");
        (s, files, out)
    }

    #[test]
    fn a_house_from_a_script() {
        let (_, files, out) = run("# Ein kleines Haus
             rect 0 0 6 4
             pushpull last 3
             line 0 2 3 6 2 3      # Firstlinie teilt das Dach
             move edge at 3 2 3 0 0 1.5
             fit
             render haus.svg 640 480
             export haus.obj
             info");
        assert_eq!(files.written.len(), 2);
        assert!(out.last().unwrap().contains("Volumen 90"), "{:?}", out);
    }

    #[test]
    fn undo_and_redo() {
        let (mut s, mut files, _) = run("rect 0 0 1 1\npushpull last 1");
        assert_eq!(s.model.face_count(), 6);
        s.run_line("undo", &mut files).unwrap();
        assert_eq!(s.model.face_count(), 1);
        s.run_line("redo", &mut files).unwrap();
        assert_eq!(s.model.face_count(), 6);
    }

    #[test]
    fn failed_commands_leave_the_model_alone() {
        let (mut s, mut files, _) = run("rect 0 0 1 1");
        assert!(s.run_line("pushpull #7 1", &mut files).is_err());
        assert!(s.run_line("pushpull last", &mut files).is_err());
        assert_eq!(s.model.face_count(), 1);
        assert!(s.run_line("undo", &mut files).is_ok());
        assert_eq!(s.model.face_count(), 0);
    }

    #[test]
    fn faces_can_be_picked_by_point() {
        let (s, _, out) = run("rect 0 0 2 2\npushpull at 1 1 0 1\narea at 1 1 1");
        assert_eq!(out.last().unwrap(), "Fläche #5: 4");
        assert!((s.model.volume() - 4.0).abs() < 1e-9);
    }

    #[test]
    fn copy_makes_a_second_box() {
        let (s, _, _) = run("rect 0 0 1 1\npushpull last 1\ncopy all 3 0 0");
        assert_eq!(s.model.face_count(), 12);
        assert!((s.model.volume() - 2.0).abs() < 1e-9);
    }

    #[test]
    fn import_reads_what_export_wrote() {
        let (s, _, _) = run("rect 0 0 2 1\npushpull last 1\nexport a.obj\nerase all\nimport a.obj");
        assert!((s.model.volume() - 2.0).abs() < 1e-9);
    }

    #[test]
    fn unknown_commands_are_reported() {
        let mut s = Session::new();
        let mut files = Memory { written: Vec::new() };
        let e = s.run_script("rect 0 0 1 1\nfly away", &mut files).unwrap_err();
        assert!(e.starts_with("Zeile 2"));
    }
}

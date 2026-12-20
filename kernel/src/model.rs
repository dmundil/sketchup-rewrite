//! Das Modell: Punkte, Kanten und Flächen, und die Werkzeuge, die es verändern.
//!
//! Flächen speichern ihre Eckpunkte als Schleife. Ihre Vorderseite zeigt in
//! Richtung der Normalen, die sich aus der Reihenfolge ergibt (rechte Hand).
//! Kanten und Flächen behalten ihre Nummer, auch wenn andere gelöscht werden.

use crate::math::{EPS, Vec3, coplanar, newell_normal};

pub type VertexId = usize;
pub type EdgeId = usize;
pub type FaceId = usize;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    pub a: VertexId,
    pub b: VertexId,
}

impl Edge {
    pub fn joins(&self, p: VertexId, q: VertexId) -> bool {
        (self.a == p && self.b == q) || (self.a == q && self.b == p)
    }

    pub fn touches(&self, v: VertexId) -> bool {
        self.a == v || self.b == v
    }

    pub fn other(&self, v: VertexId) -> VertexId {
        if self.a == v { self.b } else { self.a }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    /// Der äußere Rand, gegen den Uhrzeigersinn von vorn gesehen.
    pub outer: Vec<VertexId>,
    /// Löcher, im Uhrzeigersinn von vorn gesehen.
    pub holes: Vec<Vec<VertexId>>,
}

impl Face {
    pub fn new(outer: Vec<VertexId>) -> Face {
        Face {
            outer,
            holes: Vec::new(),
        }
    }

    /// Alle Schleifen: zuerst der Rand, dann die Löcher.
    pub fn loops(&self) -> Vec<&Vec<VertexId>> {
        let mut all = vec![&self.outer];
        for h in &self.holes {
            all.push(h);
        }
        all
    }

    /// Enthält eine Schleife die Kante p–q (in beliebiger Richtung)?
    pub fn has_edge(&self, p: VertexId, q: VertexId) -> bool {
        for l in self.loops() {
            if loop_has_edge(l, p, q) {
                return true;
            }
        }
        false
    }

    pub fn reverse(&mut self) {
        self.outer.reverse();
        for h in &mut self.holes {
            h.reverse();
        }
    }

    fn position(&self, v: VertexId) -> Option<usize> {
        let mut i = 0;
        while i < self.outer.len() {
            if self.outer[i] == v {
                return Some(i);
            }
            i += 1;
        }
        None
    }
}

#[derive(Clone, Debug)]
pub struct Model {
    pub vertices: Vec<Vec3>,
    pub edges: Vec<Option<Edge>>,
    pub faces: Vec<Option<Face>>,
    /// Abstand, unter dem zwei Punkte als derselbe Punkt gelten (Einrasten).
    pub tolerance: f64,
}

impl Default for Model {
    fn default() -> Model {
        Model::new()
    }
}

impl Model {
    pub fn new() -> Model {
        Model {
            vertices: Vec::new(),
            edges: Vec::new(),
            faces: Vec::new(),
            tolerance: 1e-6,
        }
    }

    // ----- Abfragen -------------------------------------------------------

    pub fn edge(&self, e: EdgeId) -> Option<Edge> {
        match self.edges.get(e) {
            Some(Some(edge)) => Some(*edge),
            _ => None,
        }
    }

    pub fn face(&self, f: FaceId) -> Option<&Face> {
        match self.faces.get(f) {
            Some(Some(face)) => Some(face),
            _ => None,
        }
    }

    pub fn edge_ids(&self) -> Vec<EdgeId> {
        let mut ids = Vec::new();
        let mut i = 0;
        while i < self.edges.len() {
            if self.edges[i].is_some() {
                ids.push(i);
            }
            i += 1;
        }
        ids
    }

    pub fn face_ids(&self) -> Vec<FaceId> {
        let mut ids = Vec::new();
        let mut i = 0;
        while i < self.faces.len() {
            if self.faces[i].is_some() {
                ids.push(i);
            }
            i += 1;
        }
        ids
    }

    pub fn edge_count(&self) -> usize {
        self.edge_ids().len()
    }

    pub fn face_count(&self) -> usize {
        self.face_ids().len()
    }

    pub fn edge_between(&self, p: VertexId, q: VertexId) -> Option<EdgeId> {
        let mut i = 0;
        while i < self.edges.len() {
            if let Some(e) = self.edges[i] {
                if e.joins(p, q) {
                    return Some(i);
                }
            }
            i += 1;
        }
        None
    }

    pub fn face_points(&self, f: FaceId) -> Vec<Vec3> {
        let mut points = Vec::new();
        if let Some(face) = self.face(f) {
            for v in &face.outer {
                points.push(self.vertices[*v]);
            }
        }
        points
    }

    pub fn loop_points(&self, l: &[VertexId]) -> Vec<Vec3> {
        l.iter().map(|v| self.vertices[*v]).collect()
    }

    pub fn face_normal(&self, f: FaceId) -> Vec3 {
        newell_normal(&self.face_points(f))
    }

    pub fn face_center(&self, f: FaceId) -> Vec3 {
        let points = self.face_points(f);
        let mut sum = Vec3::ZERO;
        for p in &points {
            sum = sum + *p;
        }
        if points.is_empty() {
            sum
        } else {
            sum * (1.0 / points.len() as f64)
        }
    }

    /// Flächeninhalt einer Fläche (auch nicht konvex), ohne ihre Löcher.
    pub fn face_area(&self, f: FaceId) -> f64 {
        let face = match self.face(f) {
            Some(face) => face,
            None => return 0.0,
        };
        let n = self.face_normal(f);
        let mut total = 0.0;
        for l in face.loops() {
            total += signed_area(&self.loop_points(l), n);
        }
        total
    }

    /// Wie viele Flächen grenzen an die Kante p–q?
    pub fn faces_on_edge(&self, p: VertexId, q: VertexId) -> Vec<FaceId> {
        let mut found = Vec::new();
        for f in self.face_ids() {
            if let Some(face) = self.face(f) {
                if face.has_edge(p, q) {
                    found.push(f);
                }
            }
        }
        found
    }

    /// Volumen eines geschlossenen, außen orientierten Körpers (Gaußscher Satz).
    pub fn volume(&self) -> f64 {
        let mut total = 0.0;
        for face in self.faces.iter().flatten() {
            for l in face.loops() {
                let points = self.loop_points(l);
                let mut i = 1;
                while i + 1 < points.len() {
                    total += points[0].dot(points[i].cross(points[i + 1])) / 6.0;
                    i += 1;
                }
            }
        }
        total
    }

    /// Kleinste achsenparallele Box um alle benutzten Punkte.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let used = self.used_vertices();
        if used.is_empty() {
            return None;
        }
        let mut lo = self.vertices[used[0]];
        let mut hi = lo;
        for v in &used {
            let p = self.vertices[*v];
            lo = Vec3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
            hi = Vec3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
        }
        Some((lo, hi))
    }

    /// Punkte, die zu einer Kante oder Fläche gehören.
    pub fn used_vertices(&self) -> Vec<VertexId> {
        let mut used = Vec::new();
        let mut mark = Vec::new();
        mark.resize(self.vertices.len(), false);
        for e in self.edge_ids() {
            if let Some(edge) = self.edge(e) {
                mark[edge.a] = true;
                mark[edge.b] = true;
            }
        }
        for face in self.faces.iter().flatten() {
            for l in face.loops() {
                for v in l {
                    mark[*v] = true;
                }
            }
        }
        let mut i = 0;
        while i < mark.len() {
            if mark[i] {
                used.push(i);
            }
            i += 1;
        }
        used
    }

    /// Die Fläche, auf der der Punkt liegt, wie bei einem Klick auf die Fläche.
    pub fn face_at(&self, p: Vec3) -> Option<FaceId> {
        let mut best: Option<(FaceId, f64)> = None;
        for f in self.face_ids() {
            let points = self.face_points(f);
            let n = newell_normal(&points);
            let distance = (p - points[0]).dot(n).abs();
            if distance > 1e-6 * (1.0 + p.length()) {
                continue;
            }
            if self.inside_face(f, p, n) {
                let area = self.face_area(f);
                match best {
                    Some((_, a)) if a <= area => {}
                    _ => best = Some((f, area)),
                }
            }
        }
        match best {
            Some((f, _)) => Some(f),
            None => None,
        }
    }

    /// Liegt `p` (in der Ebene der Fläche) im Rand, aber in keinem Loch?
    pub fn inside_face(&self, f: FaceId, p: Vec3, n: Vec3) -> bool {
        let face = match self.face(f) {
            Some(face) => face,
            None => return false,
        };
        if !point_in_polygon(p, &self.loop_points(&face.outer), n) {
            return false;
        }
        for h in &face.holes {
            if point_in_polygon(p, &self.loop_points(h), n) {
                return false;
            }
        }
        true
    }

    // ----- Grundoperationen ------------------------------------------------

    /// Ein Punkt; liegt er auf einem vorhandenen Punkt, rastet er dort ein.
    /// Liegt er mitten auf einer Kante, wird die Kante dort geteilt.
    pub fn vertex(&mut self, p: Vec3) -> VertexId {
        let mut i = 0;
        while i < self.vertices.len() {
            if self.vertices[i].near(p, self.tolerance) && self.is_used(i) {
                return i;
            }
            i += 1;
        }
        let id = self.vertices.len();
        self.vertices.push(p);
        if let Some(e) = self.edge_through(p) {
            self.split_edge(e, id);
        }
        id
    }

    fn is_used(&self, v: VertexId) -> bool {
        for e in self.edges.iter().flatten() {
            if e.touches(v) {
                return true;
            }
        }
        false
    }

    /// Die Kante, auf der der Punkt liegt (auch an ihren Enden).
    pub fn edge_at(&self, p: Vec3) -> Option<EdgeId> {
        let mut best: Option<(EdgeId, f64)> = None;
        for e in self.edge_ids() {
            if let Some(edge) = self.edge(e) {
                let d = segment_distance(p, self.vertices[edge.a], self.vertices[edge.b]);
                if d <= 1e-6 * (1.0 + p.length()) {
                    match best {
                        Some((_, b)) if b <= d => {}
                        _ => best = Some((e, d)),
                    }
                }
            }
        }
        match best {
            Some((e, _)) => Some(e),
            None => None,
        }
    }

    /// Eine Kante, auf deren Innerem der Punkt liegt.
    fn edge_through(&self, p: Vec3) -> Option<EdgeId> {
        for e in self.edge_ids() {
            if let Some(edge) = self.edge(e) {
                let a = self.vertices[edge.a];
                let b = self.vertices[edge.b];
                let ab = b - a;
                let len2 = ab.dot(ab);
                if len2 < EPS {
                    continue;
                }
                let t = (p - a).dot(ab) / len2;
                if t <= 0.0 || t >= 1.0 {
                    continue;
                }
                let closest = a + ab * t;
                if closest.near(p, self.tolerance) {
                    return Some(e);
                }
            }
        }
        None
    }

    /// Teilt Kante `e` am Punkt `v`, auch in den Schleifen der Flächen.
    fn split_edge(&mut self, e: EdgeId, v: VertexId) {
        let edge = match self.edge(e) {
            Some(edge) => edge,
            None => return,
        };
        self.edges[e] = Some(Edge { a: edge.a, b: v });
        self.edges.push(Some(Edge { a: v, b: edge.b }));
        let mut f = 0;
        while f < self.faces.len() {
            if let Some(face) = &mut self.faces[f] {
                insert_between(&mut face.outer, edge.a, edge.b, v);
                for h in &mut face.holes {
                    insert_between(h, edge.a, edge.b, v);
                }
            }
            f += 1;
        }
    }

    /// Fügt eine Kante ein, ohne Flächen zu suchen.
    pub fn raw_edge(&mut self, a: VertexId, b: VertexId) -> Option<EdgeId> {
        if a == b {
            return None;
        }
        if let Some(e) = self.edge_between(a, b) {
            return Some(e);
        }
        self.edges.push(Some(Edge { a, b }));
        Some(self.edges.len() - 1)
    }

    /// Fügt eine Fläche ein. Fehlende Kanten werden ergänzt.
    pub fn raw_face(&mut self, outer: Vec<VertexId>) -> FaceId {
        let n = outer.len();
        let mut i = 0;
        while i < n {
            self.raw_edge(outer[i], outer[(i + 1) % n]);
            i += 1;
        }
        self.faces.push(Some(Face::new(outer)));
        self.faces.len() - 1
    }

    fn has_face_with(&self, loop_: &[VertexId]) -> bool {
        for face in self.faces.iter().flatten() {
            if face.outer.len() == loop_.len() && loop_.iter().all(|v| face.outer.contains(v)) {
                return true;
            }
        }
        false
    }

    // ----- Werkzeuge ---------------------------------------------------------

    /// Linienwerkzeug: zeichnet eine Kante. Schließt sie eine ebene Schleife,
    /// entsteht eine Fläche; läuft sie quer über eine Fläche, wird diese geteilt.
    /// Gibt die neuen Flächen zurück.
    pub fn draw_line(&mut self, p: Vec3, q: Vec3) -> Vec<FaceId> {
        let a = self.vertex(p);
        let b = self.vertex(q);
        if a == b || self.edge_between(a, b).is_some() {
            return Vec::new();
        }
        self.raw_edge(a, b);
        if let Some(split) = self.split_face_by(a, b) {
            return split;
        }
        match self.close_loop(a, b) {
            Some(f) => vec![f],
            None => Vec::new(),
        }
    }

    /// Zeichnet einen Linienzug durch alle Punkte.
    pub fn draw_polyline(&mut self, points: &[Vec3]) -> Vec<FaceId> {
        let mut made = Vec::new();
        let mut i = 0;
        while i + 1 < points.len() {
            for f in self.draw_line(points[i], points[i + 1]) {
                made.push(f);
            }
            i += 1;
        }
        made
    }

    /// Teilt eine Fläche, deren Rand a und b enthält, entlang a–b.
    fn split_face_by(&mut self, a: VertexId, b: VertexId) -> Option<Vec<FaceId>> {
        let mid = (self.vertices[a] + self.vertices[b]) * 0.5;
        for f in self.face_ids() {
            let face = match self.face(f) {
                Some(face) => face.clone(),
                None => continue,
            };
            let (i, j) = match (face.position(a), face.position(b)) {
                (Some(i), Some(j)) => (i.min(j), i.max(j)),
                _ => continue,
            };
            if j - i == 1 || (i == 0 && j == face.outer.len() - 1) {
                continue;
            }
            let n = self.face_normal(f);
            if !self.inside_face(f, mid, n) {
                continue;
            }
            let first: Vec<VertexId> = face.outer[i..=j].to_vec();
            let mut second: Vec<VertexId> = face.outer[j..].to_vec();
            for v in &face.outer[..=i] {
                second.push(*v);
            }
            // Jedes Loch bleibt bei dem Teil, in dem es liegt.
            let first_points = self.loop_points(&first);
            let mut first_face = Face::new(first);
            let mut second_face = Face::new(second);
            for h in &face.holes {
                if point_in_polygon(self.vertices[h[0]], &first_points, n) {
                    first_face.holes.push(h.clone());
                } else {
                    second_face.holes.push(h.clone());
                }
            }
            self.faces[f] = Some(first_face);
            self.faces.push(Some(second_face));
            return Some(vec![f, self.faces.len() - 1]);
        }
        None
    }

    /// Sucht den kürzesten Weg von b zurück nach a. Ist die Schleife eben und
    /// noch keine Fläche, wird sie zur Fläche.
    fn close_loop(&mut self, a: VertexId, b: VertexId) -> Option<FaceId> {
        let count = self.vertices.len();
        let mut previous: Vec<Option<VertexId>> = Vec::new();
        previous.resize(count, None);
        let mut seen = Vec::new();
        seen.resize(count, false);
        let mut queue = vec![b];
        seen[b] = true;
        let mut head = 0;
        let mut found = false;
        while head < queue.len() && !found {
            let v = queue[head];
            head += 1;
            for e in self.edges.iter().flatten() {
                if !e.touches(v) || e.joins(a, b) {
                    continue;
                }
                let w = e.other(v);
                if seen[w] {
                    continue;
                }
                seen[w] = true;
                previous[w] = Some(v);
                if w == a {
                    found = true;
                    break;
                }
                queue.push(w);
            }
        }
        if !found {
            return None;
        }
        let mut loop_ = vec![a];
        let mut v = a;
        while let Some(p) = previous[v] {
            loop_.push(p);
            v = p;
        }
        if loop_.len() < 3 {
            return None;
        }
        let points: Vec<Vec3> = loop_.iter().map(|v| self.vertices[*v]).collect();
        if !coplanar(&points, 1e-6) || newell_normal(&points).length() < EPS {
            return None;
        }
        if self.has_face_with(&loop_) {
            return None;
        }
        let n = newell_normal(&points);
        if facing_down(n) {
            loop_.reverse();
        }
        let host = self.host_face(&points);
        let made = match host {
            // In einer vorhandenen Fläche: neue Fläche mit deren Ausrichtung,
            // und ein Loch in der vorhandenen Fläche.
            Some(h) => {
                let hn = self.face_normal(h);
                if newell_normal(&self.loop_points(&loop_)).dot(hn) < 0.0 {
                    loop_.reverse();
                }
                let mut hole = loop_.clone();
                hole.reverse();
                if let Some(Some(face)) = self.faces.get_mut(h) {
                    face.holes.push(hole);
                }
                self.raw_face(loop_)
            }
            None => self.raw_face(loop_),
        };
        Some(made)
    }

    /// Eine Fläche, in deren Ebene und Innerem alle Punkte liegen.
    fn host_face(&self, points: &[Vec3]) -> Option<FaceId> {
        for f in self.face_ids() {
            let n = self.face_normal(f);
            let base = self.face_points(f)[0];
            let mut all = true;
            for p in points {
                if (*p - base).dot(n).abs() > 1e-6 || !self.inside_face(f, *p, n) {
                    all = false;
                    break;
                }
            }
            if all {
                return Some(f);
            }
        }
        None
    }

    /// Rechteckwerkzeug: Ecke `origin`, Seiten `u` und `v`.
    pub fn rectangle(&mut self, origin: Vec3, u: Vec3, v: Vec3) -> Option<FaceId> {
        let corners = [origin, origin + u, origin + u + v, origin + v, origin];
        self.draw_polyline(&corners).last().copied()
    }

    /// Vieleck- bzw. Kreiswerkzeug: regelmäßiges n-Eck um `center` in der Ebene mit Normale `normal`.
    pub fn circle(&mut self, center: Vec3, normal: Vec3, radius: f64, segments: usize) -> Option<FaceId> {
        let segments = segments.max(3);
        let n = normal.normalized();
        let helper = if n.z.abs() < 0.9 { Vec3::Z } else { Vec3::X };
        let u = n.cross(helper).normalized() * radius;
        let start = center + u;
        let mut points = Vec::new();
        let mut i = 0;
        while i <= segments {
            let degrees = 360.0 * (i % segments) as f64 / segments as f64;
            points.push(if i % segments == 0 {
                start
            } else {
                start.rotated(center, n, degrees)
            });
            i += 1;
        }
        self.draw_polyline(&points).last().copied()
    }

    /// Drücken/Ziehen: verschiebt eine Fläche entlang ihrer Normalen und baut
    /// die Seitenwände. Gibt die verschobene Fläche zurück.
    ///
    /// Grenzt die Fläche an keine andere (eine frei gezeichnete Fläche), bleibt
    /// eine Kopie als Boden stehen und es entsteht ein Körper. Sonst wird die
    /// Fläche aus dem Körper heraus- oder in ihn hineingeschoben.
    pub fn push_pull(&mut self, f: FaceId, distance: f64) -> Result<FaceId, String> {
        let mut face = match self.face(f) {
            Some(face) => face.clone(),
            None => return Err(format!("Fläche {} gibt es nicht", f)),
        };
        if distance.abs() < EPS {
            return Ok(f);
        }
        let mut free = true;
        for l in face.loops() {
            let n = l.len();
            let mut i = 0;
            while i < n {
                if self.faces_on_edge(l[i], l[(i + 1) % n]).len() > 1 {
                    free = false;
                }
                i += 1;
            }
        }
        let mut distance = distance;
        if free && distance < 0.0 {
            // Eine freie Fläche nach hinten ziehen: der Körper liegt hinter ihr.
            face.reverse();
            distance = -distance;
        }
        let normal = newell_normal(&self.loop_points(&face.outer));
        let offset = normal * distance;
        if free {
            let mut bottom = face.clone();
            bottom.reverse();
            self.faces[f] = Some(bottom);
        } else {
            self.faces[f] = None;
        }
        let mut moved = Face::new(Vec::new());
        let mut first = true;
        for l in face.loops() {
            let mut top = Vec::new();
            for v in l {
                let p = self.vertices[*v] + offset;
                self.vertices.push(p);
                top.push(self.vertices.len() - 1);
            }
            let n = l.len();
            let mut i = 0;
            while i < n {
                let j = (i + 1) % n;
                self.raw_face(vec![l[i], l[j], top[j], top[i]]);
                i += 1;
            }
            if first {
                moved.outer = top;
                first = false;
            } else {
                moved.holes.push(top);
            }
        }
        for l in moved.loops() {
            let n = l.len();
            let mut i = 0;
            while i < n {
                self.raw_edge(l[i], l[(i + 1) % n]);
                i += 1;
            }
        }
        self.faces.push(Some(moved));
        Ok(self.faces.len() - 1)
    }

    /// Verschieben: bewegt Punkte; angrenzende Kanten und Flächen dehnen sich mit.
    pub fn move_vertices(&mut self, ids: &[VertexId], delta: Vec3) {
        for v in unique(ids) {
            self.vertices[v] = self.vertices[v] + delta;
        }
    }

    /// Drehen: dreht Punkte um eine Achse durch `origin`.
    pub fn rotate_vertices(&mut self, ids: &[VertexId], origin: Vec3, axis: Vec3, degrees: f64) {
        for v in unique(ids) {
            self.vertices[v] = self.vertices[v].rotated(origin, axis, degrees);
        }
    }

    /// Skalieren um einen Fixpunkt.
    pub fn scale_vertices(&mut self, ids: &[VertexId], origin: Vec3, factor: Vec3) {
        for v in unique(ids) {
            let d = self.vertices[v] - origin;
            self.vertices[v] = origin + Vec3::new(d.x * factor.x, d.y * factor.y, d.z * factor.z);
        }
    }

    /// Alle Punkte einer Fläche, auch die ihrer Löcher.
    pub fn face_vertices(&self, f: FaceId) -> Vec<VertexId> {
        let mut out = Vec::new();
        if let Some(face) = self.face(f) {
            for l in face.loops() {
                for v in l {
                    out.push(*v);
                }
            }
        }
        out
    }

    /// Radiergummi für Kanten: entfernt die Kante und alle Flächen an ihr.
    pub fn erase_edge(&mut self, e: EdgeId) -> bool {
        let edge = match self.edge(e) {
            Some(edge) => edge,
            None => return false,
        };
        for f in self.faces_on_edge(edge.a, edge.b) {
            self.faces[f] = None;
        }
        self.edges[e] = None;
        true
    }

    /// Entfernt eine Fläche; ihre Kanten bleiben stehen.
    pub fn erase_face(&mut self, f: FaceId) -> bool {
        if self.face(f).is_none() {
            return false;
        }
        self.faces[f] = None;
        true
    }

    /// Kehrt die Orientierung einer Fläche um.
    pub fn reverse_face(&mut self, f: FaceId) -> bool {
        match self.faces.get_mut(f) {
            Some(Some(face)) => {
                face.reverse();
                true
            }
            _ => false,
        }
    }
}

fn loop_has_edge(l: &[VertexId], p: VertexId, q: VertexId) -> bool {
    let n = l.len();
    let mut i = 0;
    while i < n {
        let a = l[i];
        let b = l[(i + 1) % n];
        if (a == p && b == q) || (a == q && b == p) {
            return true;
        }
        i += 1;
    }
    false
}

/// Fügt `v` in jede Schleife ein, in der a und b benachbart sind.
fn insert_between(l: &mut Vec<VertexId>, a: VertexId, b: VertexId, v: VertexId) {
    let n = l.len();
    let mut i = 0;
    while i < n {
        let p = l[i];
        let q = l[(i + 1) % n];
        if (p == a && q == b) || (p == b && q == a) {
            l.insert(i + 1, v);
            return;
        }
        i += 1;
    }
}

/// Neue Flächen sollen nach oben bzw. nach +y/+x zeigen.
fn facing_down(n: Vec3) -> bool {
    if n.z.abs() > 1e-9 {
        n.z < 0.0
    } else if n.y.abs() > 1e-9 {
        n.y < 0.0
    } else {
        n.x < 0.0
    }
}

fn unique(ids: &[VertexId]) -> Vec<VertexId> {
    let mut out: Vec<VertexId> = Vec::new();
    for v in ids {
        if !out.contains(v) {
            out.push(*v);
        }
    }
    out
}

/// Flächeninhalt einer Schleife mit Vorzeichen bezüglich der Normalen `n`.
pub fn signed_area(points: &[Vec3], n: Vec3) -> f64 {
    let mut sum = Vec3::ZERO;
    let count = points.len();
    let mut i = 0;
    while i < count {
        sum = sum + points[i].cross(points[(i + 1) % count]);
        i += 1;
    }
    sum.dot(n) * 0.5
}

/// Liegt `p` innerhalb des ebenen Polygons (Strahltest in der Projektion)?
pub fn point_in_polygon(p: Vec3, points: &[Vec3], normal: Vec3) -> bool {
    let (ax, ay) = if normal.x.abs() >= normal.y.abs() && normal.x.abs() >= normal.z.abs() {
        (1, 2)
    } else if normal.y.abs() >= normal.z.abs() {
        (2, 0)
    } else {
        (0, 1)
    };
    let px = coord(p, ax);
    let py = coord(p, ay);
    let mut inside = false;
    let n = points.len();
    let mut i = 0;
    while i < n {
        let a = points[i];
        let b = points[(i + 1) % n];
        let (x1, y1, x2, y2) = (coord(a, ax), coord(a, ay), coord(b, ax), coord(b, ay));
        if (y1 > py) != (y2 > py) {
            let x = x1 + (py - y1) * (x2 - x1) / (y2 - y1);
            if px < x {
                inside = !inside;
            }
        }
        i += 1;
    }
    inside
}

/// Abstand eines Punkts von der Strecke a–b.
pub fn segment_distance(p: Vec3, a: Vec3, b: Vec3) -> f64 {
    let ab = b - a;
    let len2 = ab.dot(ab);
    if len2 < EPS {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len2).max(0.0).min(1.0);
    p.distance(a + ab * t)
}

fn coord(p: Vec3, axis: usize) -> f64 {
    match axis {
        0 => p.x,
        1 => p.y,
        _ => p.z,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ground_rect(m: &mut Model, w: f64, d: f64) -> FaceId {
        m.rectangle(Vec3::ZERO, Vec3::new(w, 0.0, 0.0), Vec3::new(0.0, d, 0.0))
            .expect("Fläche")
    }

    #[test]
    fn rectangle_makes_a_face_facing_up() {
        let mut m = Model::new();
        let f = ground_rect(&mut m, 4.0, 3.0);
        assert_eq!(m.face_count(), 1);
        assert_eq!(m.edge_count(), 4);
        assert!(m.face_normal(f).near(Vec3::Z, 1e-12));
        assert!((m.face_area(f) - 12.0).abs() < 1e-12);
    }

    #[test]
    fn lines_closing_a_triangle_make_a_face() {
        let mut m = Model::new();
        let a = Vec3::new(0.0, 0.0, 0.0);
        let b = Vec3::new(2.0, 0.0, 0.0);
        let c = Vec3::new(0.0, 2.0, 0.0);
        assert!(m.draw_line(a, b).is_empty());
        assert!(m.draw_line(b, c).is_empty());
        assert_eq!(m.draw_line(c, a).len(), 1);
        assert_eq!(m.face_count(), 1);
    }

    #[test]
    fn push_pull_makes_a_box() {
        let mut m = Model::new();
        let f = ground_rect(&mut m, 4.0, 3.0);
        let top = m.push_pull(f, 2.0).expect("push/pull");
        assert_eq!(m.face_count(), 6);
        assert_eq!(m.edge_count(), 12);
        assert!(m.face_normal(top).near(Vec3::Z, 1e-12));
        assert!(m.face_normal(f).near(-Vec3::Z, 1e-12));
        assert!((m.volume() - 24.0).abs() < 1e-9);
    }

    #[test]
    fn pulling_a_free_face_backwards_keeps_the_solid_outward() {
        let mut m = Model::new();
        let f = ground_rect(&mut m, 1.0, 1.0);
        m.push_pull(f, -2.0).expect("push/pull");
        assert!((m.volume() - 2.0).abs() < 1e-9);
    }

    #[test]
    fn pushing_the_top_again_extends_the_box() {
        let mut m = Model::new();
        let f = ground_rect(&mut m, 1.0, 1.0);
        let top = m.push_pull(f, 1.0).unwrap();
        let top2 = m.push_pull(top, 1.0).unwrap();
        assert!((m.volume() - 2.0).abs() < 1e-9);
        assert!(m.face(top).is_none());
        assert!((m.face_center(top2).z - 2.0).abs() < 1e-12);
    }

    #[test]
    fn pushing_into_a_box_cuts_a_pocket() {
        let mut m = Model::new();
        let f = ground_rect(&mut m, 4.0, 4.0);
        let top = m.push_pull(f, 2.0).unwrap();
        // Ein Rechteck auf die Oberseite zeichnen; es teilt die Fläche.
        let inner = m
            .rectangle(
                Vec3::new(1.0, 1.0, 2.0),
                Vec3::new(2.0, 0.0, 0.0),
                Vec3::new(0.0, 2.0, 0.0),
            )
            .expect("inneres Rechteck");
        assert!(m.face(top).is_some());
        m.push_pull(inner, -1.0).unwrap();
        assert!((m.volume() - (32.0 - 4.0)).abs() < 1e-9, "Volumen {}", m.volume());
    }

    #[test]
    fn a_line_across_a_face_splits_it() {
        let mut m = Model::new();
        ground_rect(&mut m, 4.0, 2.0);
        let made = m.draw_line(Vec3::new(2.0, 0.0, 0.0), Vec3::new(2.0, 2.0, 0.0));
        assert_eq!(made.len(), 2);
        assert_eq!(m.face_count(), 2);
        for f in made {
            assert!((m.face_area(f) - 4.0).abs() < 1e-12);
        }
    }

    #[test]
    fn moving_a_face_stretches_its_neighbours() {
        let mut m = Model::new();
        let f = ground_rect(&mut m, 1.0, 1.0);
        let top = m.push_pull(f, 1.0).unwrap();
        let ids = m.face_vertices(top);
        m.move_vertices(&ids, Vec3::new(0.0, 0.0, 2.0));
        assert!((m.volume() - 3.0).abs() < 1e-9);
    }

    #[test]
    fn circle_has_the_right_area() {
        let mut m = Model::new();
        let f = m.circle(Vec3::ZERO, Vec3::Z, 1.0, 48).unwrap();
        let expected = 0.5 * 48.0 * (2.0 * std::f64::consts::PI / 48.0).sin();
        assert!((m.face_area(f) - expected).abs() < 1e-9);
        assert!(m.face_normal(f).near(Vec3::Z, 1e-9));
    }

    #[test]
    fn erasing_an_edge_removes_its_faces() {
        let mut m = Model::new();
        let f = ground_rect(&mut m, 1.0, 1.0);
        m.push_pull(f, 1.0).unwrap();
        let e = m.edge_ids()[0];
        m.erase_edge(e);
        assert_eq!(m.face_count(), 4);
        assert_eq!(m.edge_count(), 11);
    }

    #[test]
    fn face_at_picks_the_face_under_a_point() {
        let mut m = Model::new();
        let f = ground_rect(&mut m, 2.0, 2.0);
        let top = m.push_pull(f, 1.0).unwrap();
        assert_eq!(m.face_at(Vec3::new(1.0, 1.0, 1.0)), Some(top));
        assert_eq!(m.face_at(Vec3::new(1.0, 1.0, 0.0)), Some(f));
        assert_eq!(m.face_at(Vec3::new(5.0, 5.0, 0.0)), None);
    }

    #[test]
    fn rotating_keeps_the_volume() {
        let mut m = Model::new();
        let f = ground_rect(&mut m, 2.0, 1.0);
        m.push_pull(f, 1.0).unwrap();
        let all = m.used_vertices();
        m.rotate_vertices(&all, Vec3::ZERO, Vec3::Z, 33.0);
        assert!((m.volume() - 2.0).abs() < 1e-9);
    }
}

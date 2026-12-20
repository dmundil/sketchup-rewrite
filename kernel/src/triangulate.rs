//! Zerlegt Flächen (auch nicht konvexe, mit Löchern) in Dreiecke, für die
//! Anzeige auf der Grafikkarte.

use crate::math::Vec3;
use crate::model::{Face, FaceId, Model, VertexId};

/// Verbindet die Löcher über Brücken mit dem Rand zu einer einzigen Schleife.
pub fn merge_holes(model: &Model, face: &Face) -> Vec<VertexId> {
    let mut l = face.outer.clone();
    for h in &face.holes {
        l = bridge(model, &l, h);
    }
    l
}

/// Verbindet Rand und Loch an ihren nächsten Punkten zu einer Schleife.
fn bridge(model: &Model, outer: &[VertexId], hole: &[VertexId]) -> Vec<VertexId> {
    let (mut bi, mut bj, mut best) = (0, 0, f64::MAX);
    for (i, &o) in outer.iter().enumerate() {
        for (j, &h) in hole.iter().enumerate() {
            let d = model.vertices[o].distance(model.vertices[h]);
            if d < best {
                (bi, bj, best) = (i, j, d);
            }
        }
    }
    let mut l: Vec<VertexId> = outer[..=bi].to_vec();
    l.extend_from_slice(&hole[bj..]);
    l.extend_from_slice(&hole[..=bj]);
    l.extend_from_slice(&outer[bi..]);
    l
}

/// Dreiecke einer Fläche, gleich orientiert wie die Fläche.
pub fn triangulate(model: &Model, f: FaceId) -> Vec<[VertexId; 3]> {
    let face = match model.face(f) {
        Some(face) => face,
        None => return Vec::new(),
    };
    let l = merge_holes(model, face);
    let n = model.face_normal(f);
    let helper = if n.z.abs() < 0.9 { Vec3::Z } else { Vec3::X };
    let u = helper.cross(n).normalized();
    let v = n.cross(u);
    let flat: Vec<(f64, f64)> = l
        .iter()
        .map(|&id| {
            let p = model.vertices[id];
            (p.dot(u), p.dot(v))
        })
        .collect();
    ear_clip(&flat)
        .into_iter()
        .map(|[a, b, c]| [l[a], l[b], l[c]])
        .collect()
}

/// Ohrenschneiden auf einem einfachen Polygon gegen den Uhrzeigersinn.
/// Gibt Indizes in `points` zurück.
pub fn ear_clip(points: &[(f64, f64)]) -> Vec<[usize; 3]> {
    let mut idx: Vec<usize> = (0..points.len()).collect();
    let mut out = Vec::new();
    let mut guard = 0;
    while idx.len() > 3 && guard < points.len() * points.len() + 10 {
        guard += 1;
        let m = idx.len();
        let mut clipped = false;
        for k in 0..m {
            let (a, b, c) = (idx[(k + m - 1) % m], idx[k], idx[(k + 1) % m]);
            if cross(points[a], points[b], points[c]) <= 1e-12 {
                continue;
            }
            let blocked = idx.iter().any(|&o| {
                o != a
                    && o != b
                    && o != c
                    && points[o] != points[a]
                    && points[o] != points[b]
                    && points[o] != points[c]
                    && inside_triangle(points[o], points[a], points[b], points[c])
            });
            if !blocked {
                out.push([a, b, c]);
                idx.remove(k);
                clipped = true;
                break;
            }
        }
        if !clipped {
            // Entartetes Polygon (z. B. kollineare Punkte): einen Punkt mit
            // verschwindender Fläche entfernen, sonst als Fächer schließen.
            let m = idx.len();
            match (0..m)
                .find(|&k| cross(points[idx[(k + m - 1) % m]], points[idx[k]], points[idx[(k + 1) % m]]).abs() <= 1e-12)
            {
                Some(k) => {
                    idx.remove(k);
                }
                None => break,
            }
        }
    }
    if idx.len() == 3 {
        out.push([idx[0], idx[1], idx[2]]);
    } else if idx.len() > 3 {
        for k in 1..idx.len() - 1 {
            out.push([idx[0], idx[k], idx[k + 1]]);
        }
    }
    out
}

fn cross(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> f64 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

fn inside_triangle(p: (f64, f64), a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> bool {
    cross(a, b, p) >= 0.0 && cross(b, c, p) >= 0.0 && cross(c, a, p) >= 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(model: &Model, tris: &[[VertexId; 3]], n: Vec3) -> f64 {
        tris.iter()
            .map(|t| {
                let (a, b, c) = (model.vertices[t[0]], model.vertices[t[1]], model.vertices[t[2]]);
                (b - a).cross(c - a).dot(n) * 0.5
            })
            .sum()
    }

    #[test]
    fn an_l_shape_is_covered_exactly() {
        let mut m = Model::new();
        let pts = [
            (0.0, 0.0),
            (3.0, 0.0),
            (3.0, 1.0),
            (1.0, 1.0),
            (1.0, 3.0),
            (0.0, 3.0),
            (0.0, 0.0),
        ];
        let line: Vec<Vec3> = pts.iter().map(|&(x, y)| Vec3::new(x, y, 0.0)).collect();
        let f = *m.draw_polyline(&line).last().unwrap();
        let tris = triangulate(&m, f);
        assert_eq!(tris.len(), 4);
        assert!((area(&m, &tris, Vec3::Z) - 5.0).abs() < 1e-9);
    }

    #[test]
    fn a_face_with_a_hole_leaves_the_hole_open() {
        let mut m = Model::new();
        let outer = m
            .rectangle(Vec3::ZERO, Vec3::new(4.0, 0.0, 0.0), Vec3::new(0.0, 4.0, 0.0))
            .unwrap();
        m.rectangle(
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(0.0, 2.0, 0.0),
        );
        let tris = triangulate(&m, outer);
        assert!((area(&m, &tris, Vec3::Z) - 12.0).abs() < 1e-9);
        for t in &tris {
            let c = (m.vertices[t[0]] + m.vertices[t[1]] + m.vertices[t[2]]) * (1.0 / 3.0);
            assert!(!(c.x > 1.0 && c.x < 3.0 && c.y > 1.0 && c.y < 3.0), "Dreieck im Loch");
        }
    }

    #[test]
    fn a_circle_becomes_n_minus_two_triangles() {
        let mut m = Model::new();
        let f = m.circle(Vec3::ZERO, Vec3::Y, 2.0, 24).unwrap();
        let tris = triangulate(&m, f);
        assert_eq!(tris.len(), 22);
        assert!((area(&m, &tris, m.face_normal(f)) - m.face_area(f)).abs() < 1e-9);
    }
}

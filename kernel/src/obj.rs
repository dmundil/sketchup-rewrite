//! Austausch im Wavefront-OBJ-Format, das fast jedes 3D-Programm liest.

use crate::math::Vec3;
use crate::model::{Model, VertexId};

/// Schreibt alle Flächen und freien Kanten. Flächen mit Löchern werden über
/// eine Brücke zu einer einzigen Schleife verbunden.
pub fn export_obj(model: &Model) -> String {
    let used = model.used_vertices();
    let mut index = Vec::new();
    index.resize(model.vertices.len(), 0usize);
    let mut out = String::from("# Exportiert von skizze\n");
    let mut n = 1;
    for v in &used {
        let p = model.vertices[*v];
        out.push_str(&format!("v {} {} {}\n", p.x, p.y, p.z));
        index[*v] = n;
        n += 1;
    }
    for f in model.face_ids() {
        let face = match model.face(f) {
            Some(face) => face,
            None => continue,
        };
        let mut l = face.outer.clone();
        for h in &face.holes {
            l = bridge(model, &l, h);
        }
        out.push('f');
        for v in &l {
            out.push_str(&format!(" {}", index[*v]));
        }
        out.push('\n');
    }
    for e in model.edge_ids() {
        if let Some(edge) = model.edge(e) {
            if model.faces_on_edge(edge.a, edge.b).is_empty() {
                out.push_str(&format!("l {} {}\n", index[edge.a], index[edge.b]));
            }
        }
    }
    out
}

/// Verbindet Rand und Loch an ihren nächsten Punkten zu einer Schleife.
fn bridge(model: &Model, outer: &[VertexId], hole: &[VertexId]) -> Vec<VertexId> {
    let (mut bi, mut bj, mut best) = (0, 0, f64::MAX);
    let mut i = 0;
    while i < outer.len() {
        let mut j = 0;
        while j < hole.len() {
            let d = model.vertices[outer[i]].distance(model.vertices[hole[j]]);
            if d < best {
                best = d;
                bi = i;
                bj = j;
            }
            j += 1;
        }
        i += 1;
    }
    let mut l: Vec<VertexId> = outer[..=bi].to_vec();
    for v in &hole[bj..] {
        l.push(*v);
    }
    for v in &hole[..=bj] {
        l.push(*v);
    }
    for v in &outer[bi..] {
        l.push(*v);
    }
    l
}

/// Liest Punkte (`v`), Flächen (`f`) und Linien (`l`) in ein Modell.
pub fn import_obj(text: &str, model: &mut Model) -> Result<usize, String> {
    let mut points: Vec<Vec3> = Vec::new();
    let mut ids: Vec<Option<VertexId>> = Vec::new();
    let mut faces = 0;
    let mut number = 0;
    for line in text.lines() {
        number += 1;
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.is_empty() {
            continue;
        }
        match words[0] {
            "v" => {
                if words.len() < 4 {
                    return Err(format!("Zeile {}: v braucht drei Zahlen", number));
                }
                let mut c = [0.0; 3];
                let mut k = 0;
                while k < 3 {
                    c[k] = match words[k + 1].parse::<f64>() {
                        Ok(x) => x,
                        Err(_) => return Err(format!("Zeile {}: keine Zahl: {}", number, words[k + 1])),
                    };
                    k += 1;
                }
                points.push(Vec3::new(c[0], c[1], c[2]));
                ids.push(None);
            }
            "f" | "l" => {
                let mut l = Vec::new();
                for w in &words[1..] {
                    let first = match w.split('/').next() {
                        Some(first) => first,
                        None => continue,
                    };
                    let i: i64 = match first.parse() {
                        Ok(i) => i,
                        Err(_) => return Err(format!("Zeile {}: kein Index: {}", number, w)),
                    };
                    let k = if i < 0 { points.len() as i64 + i } else { i - 1 };
                    if k < 0 || k as usize >= points.len() {
                        return Err(format!("Zeile {}: Index {} gibt es nicht", number, i));
                    }
                    let k = k as usize;
                    let id = match ids[k] {
                        Some(id) => id,
                        None => {
                            let id = model.vertex(points[k]);
                            ids[k] = Some(id);
                            id
                        }
                    };
                    l.push(id);
                }
                if words[0] == "f" && l.len() >= 3 {
                    model.raw_face(l);
                    faces += 1;
                } else {
                    let mut i = 0;
                    while i + 1 < l.len() {
                        model.raw_edge(l[i], l[i + 1]);
                        i += 1;
                    }
                }
            }
            _ => {}
        }
    }
    Ok(faces)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_survives_a_round_trip() {
        let mut m = Model::new();
        let f = m
            .rectangle(Vec3::ZERO, Vec3::new(3.0, 0.0, 0.0), Vec3::new(0.0, 2.0, 0.0))
            .unwrap();
        m.push_pull(f, 1.0).unwrap();
        let text = export_obj(&m);
        assert_eq!(text.matches("\nv ").count(), 8);
        assert_eq!(text.matches("\nf ").count(), 6);
        let mut back = Model::new();
        assert_eq!(import_obj(&text, &mut back), Ok(6));
        assert!((back.volume() - 6.0).abs() < 1e-9);
        assert_eq!(back.edge_count(), 12);
    }

    #[test]
    fn a_face_with_a_hole_is_bridged() {
        let mut m = Model::new();
        m.rectangle(Vec3::ZERO, Vec3::new(4.0, 0.0, 0.0), Vec3::new(0.0, 4.0, 0.0))
            .unwrap();
        m.rectangle(
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(0.0, 2.0, 0.0),
        )
        .unwrap();
        let text = export_obj(&m);
        assert_eq!(text.matches("\nf ").count(), 2);
    }
}

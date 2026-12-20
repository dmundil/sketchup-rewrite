//! Zeichnet das Modell als SVG: schattierte Flächen, Kanten und Achsen.
//!
//! Die Flächen werden von hinten nach vorn gemalt (Maleralgorithmus), so dass
//! verdeckte Kanten unter näheren Flächen verschwinden.

use crate::camera::{Camera, ScreenPoint};
use crate::math::Vec3;
use crate::model::Model;

enum Item {
    Face {
        loops: Vec<Vec<ScreenPoint>>,
        fill: (u8, u8, u8),
    },
    Line {
        a: ScreenPoint,
        b: ScreenPoint,
        color: &'static str,
        width: f64,
    },
}

struct Placed {
    depth: f64,
    item: Item,
}

/// Farbe der Vorderseite (warmes Weiß) und der Rückseite (Graublau).
const FRONT: (f64, f64, f64) = (245.0, 240.0, 228.0);
const BACK: (f64, f64, f64) = (150.0, 162.0, 190.0);

pub fn render_svg(model: &Model, camera: &Camera, width: u32, height: u32) -> String {
    let (w, h) = (width as f64, height as f64);
    let eye = camera.eye();
    let (forward, right, up) = camera.basis();
    let light = (up * 0.8 + right * -0.4 - forward * 0.6).normalized();
    let mut placed: Vec<Placed> = Vec::new();

    for f in model.face_ids() {
        let face = match model.face(f) {
            Some(face) => face,
            None => continue,
        };
        let mut loops = Vec::new();
        let mut depth = 0.0;
        let mut count = 0.0;
        let mut visible = true;
        for l in face.loops() {
            let mut projected = Vec::new();
            for v in l {
                match camera.project(model.vertices[*v], w, h) {
                    Some(s) => {
                        depth += s.depth;
                        count += 1.0;
                        projected.push(s);
                    }
                    None => visible = false,
                }
            }
            loops.push(projected);
        }
        if !visible || count == 0.0 {
            continue;
        }
        let n = model.face_normal(f);
        let towards_eye = (eye - model.face_center(f)).dot(n) >= 0.0;
        // Die Rückseite einer Fläche in einem geschlossenen Körper ist immer
        // verdeckt; sie wegzulassen hilft dem Maleralgorithmus.
        if !towards_eye && closed_around(model, f) {
            continue;
        }
        let (base, normal) = if towards_eye { (FRONT, n) } else { (BACK, -n) };
        let shade = 0.62 + 0.38 * normal.dot(light).max(0.0);
        let fill = (
            channel(base.0 * shade),
            channel(base.1 * shade),
            channel(base.2 * shade),
        );
        placed.push(Placed {
            depth: depth / count,
            item: Item::Face { loops, fill },
        });
    }

    for e in model.edge_ids() {
        let edge = match model.edge(e) {
            Some(edge) => edge,
            None => continue,
        };
        if !model.faces_on_edge(edge.a, edge.b).is_empty() {
            continue;
        }
        let (pa, pb) = (model.vertices[edge.a], model.vertices[edge.b]);
        if let (Some(a), Some(b)) = (camera.project(pa, w, h), camera.project(pb, w, h)) {
            let depth = (a.depth + b.depth) * 0.5 - 1e-6;
            placed.push(Placed {
                depth,
                item: Item::Line {
                    a,
                    b,
                    color: "#222222",
                    width: 1.4,
                },
            });
        }
    }

    // Achsen: rot = x, grün = y, blau = z.
    let reach = axis_length(model);
    let axes = [(Vec3::X, "#d22c2c"), (Vec3::Y, "#2a9d3a"), (Vec3::Z, "#2c5fd2")];
    let mut axis_lines = Vec::new();
    for (dir, color) in axes {
        if let (Some(a), Some(b)) = (camera.project(Vec3::ZERO, w, h), camera.project(dir * reach, w, h)) {
            axis_lines.push(Item::Line {
                a,
                b,
                color,
                width: 1.0,
            });
        }
    }

    placed.sort_by(|p, q| q.depth.partial_cmp(&p.depth).unwrap_or(std::cmp::Ordering::Equal));

    let mut svg = String::new();
    svg.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">\n",
        width, height, width, height
    ));
    svg.push_str(&format!(
        "<rect width=\"{}\" height=\"{}\" fill=\"#eef2f6\"/>\n",
        width, height
    ));
    for item in &axis_lines {
        write_item(&mut svg, item);
    }
    for p in &placed {
        write_item(&mut svg, &p.item);
    }
    svg.push_str("</svg>\n");
    svg
}

/// Grenzt die Fläche an jeder Kante an eine weitere Fläche?
fn closed_around(model: &Model, f: usize) -> bool {
    let face = match model.face(f) {
        Some(face) => face,
        None => return false,
    };
    for l in face.loops() {
        let n = l.len();
        let mut i = 0;
        while i < n {
            if model.faces_on_edge(l[i], l[(i + 1) % n]).len() < 2 {
                return false;
            }
            i += 1;
        }
    }
    true
}

fn axis_length(model: &Model) -> f64 {
    match model.bounds() {
        Some((lo, hi)) => ((hi - lo).length() * 0.75).max(1.0),
        None => 5.0,
    }
}

fn channel(v: f64) -> u8 {
    v.max(0.0).min(255.0) as u8
}

fn write_item(svg: &mut String, item: &Item) {
    match item {
        Item::Face { loops, fill } => {
            let mut d = String::new();
            for l in loops {
                let mut first = true;
                for s in l {
                    d.push_str(if first { "M" } else { "L" });
                    d.push_str(&format!("{:.2} {:.2} ", s.x, s.y));
                    first = false;
                }
                d.push_str("Z ");
            }
            svg.push_str(&format!(
                "<path d=\"{}\" fill=\"rgb({},{},{})\" fill-rule=\"evenodd\" stroke=\"#222222\" stroke-width=\"1.4\" stroke-linejoin=\"round\"/>\n",
                d.trim_end(),
                fill.0,
                fill.1,
                fill.2
            ));
        }
        Item::Line { a, b, color, width } => {
            svg.push_str(&format!(
                "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\"/>\n",
                a.x, a.y, b.x, b.y, color, width
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_renders_six_faces() {
        let mut m = Model::new();
        let f = m
            .rectangle(Vec3::ZERO, Vec3::new(2.0, 0.0, 0.0), Vec3::new(0.0, 2.0, 0.0))
            .unwrap();
        m.push_pull(f, 2.0).unwrap();
        let mut c = Camera::default();
        let (lo, hi) = m.bounds().unwrap();
        c.zoom_extents(lo, hi);
        let svg = render_svg(&m, &c, 400, 300);
        assert!(svg.starts_with("<svg"));
        assert_eq!(svg.matches("<path").count(), 3); // drei Seiten sind abgewandt
        assert_eq!(svg.matches("<line").count(), 3);
    }
}

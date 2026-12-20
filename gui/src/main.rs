#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

//! `skizze-gui`: 3D-Modellieren mit der Maus.
//!
//!     skizze-gui                # leeres Modell
//!     skizze-gui haus.skz       # Skript ausführen und das Ergebnis zeigen
//!     skizze-gui modell.obj     # OBJ-Datei öffnen

use std::collections::HashMap;

use eframe::egui::{
    self, Align2, Color32, FontId, Key, Mesh, Modifiers, Painter, PointerButton, Pos2, Rect, Sense, Shape, Stroke,
};
use kernel::camera::Camera;
use kernel::math::Vec3;
use kernel::model::Model;
use kernel::obj::{export_obj, import_obj};
use kernel::pick::{Pointer, SnapKind};
use kernel::render::render_svg;
use kernel::script::{Files, Session};
use kernel::triangulate::triangulate;
use skizze_gui::tools::{Editor, Selected, ToolKind};

const FRONT: [f32; 3] = [245.0, 240.0, 228.0];
const BACK: [f32; 3] = [150.0, 162.0, 190.0];
const EDGE: Color32 = Color32::from_rgb(30, 30, 30);
const SELECTED: Color32 = Color32::from_rgb(40, 110, 230);
const HOVER: Color32 = Color32::from_rgb(255, 150, 40);
const AXES: [Color32; 3] = [
    Color32::from_rgb(210, 45, 45),
    Color32::from_rgb(40, 160, 60),
    Color32::from_rgb(45, 95, 210),
];

fn main() -> eframe::Result {
    let mut app = App::default();
    if let Some(path) = std::env::args().nth(1) {
        app.open(&path);
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_title("skizze")
            // Muss zum Namen der Desktop-Datei passen, damit Wayland und X11 das Icon finden.
            .with_app_id("io.github.dmundil.sketchup-rewrite"),
        ..Default::default()
    };
    eframe::run_native("skizze", options, Box::new(|_| Ok(Box::new(app))))
}

struct Disk;

impl Files for Disk {
    fn read(&mut self, path: &str) -> Result<String, String> {
        std::fs::read_to_string(path).map_err(|e| format!("{} lässt sich nicht lesen: {}", path, e))
    }

    fn write(&mut self, path: &str, contents: &str) -> Result<(), String> {
        std::fs::write(path, contents).map_err(|e| format!("{} lässt sich nicht schreiben: {}", path, e))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum FileAction {
    Open,
    SaveObj,
    ExportSvg,
}

impl FileAction {
    fn title(&self) -> &'static str {
        match self {
            FileAction::Open => "Öffnen (.skz oder .obj)",
            FileAction::SaveObj => "Speichern als OBJ",
            FileAction::ExportSvg => "Bild als SVG exportieren",
        }
    }
}

#[derive(Default)]
struct App {
    editor: Editor,
    /// Inhalt der Maßeingabe unten rechts.
    measure: String,
    /// Offener Dateidialog und eingegebener Pfad.
    file: Option<(FileAction, String)>,
    console_open: bool,
    command: String,
    log: Vec<String>,
    /// Größe der Zeichenfläche beim letzten Bild.
    view: (f64, f64),
}

impl App {
    fn open(&mut self, path: &str) {
        let text = match Disk.read(path) {
            Ok(text) => text,
            Err(e) => {
                self.editor.status = e;
                return;
            }
        };
        if path.to_lowercase().ends_with(".obj") {
            let mut model = Model::new();
            match import_obj(&text, &mut model) {
                Ok(n) => {
                    self.editor.replace_model(model);
                    self.editor.status = format!("{}: {} Flächen", path, n);
                }
                Err(e) => self.editor.status = e,
            }
        } else {
            let mut session = Session::new();
            match session.run_script(&text, &mut Disk) {
                Ok(_) => {
                    let camera = session.camera;
                    self.editor.replace_model(session.model);
                    self.editor.session.camera = camera;
                    self.editor.session.fit();
                    self.editor.status = format!("{} ausgeführt", path);
                }
                Err(e) => self.editor.status = e,
            }
        }
    }

    fn run_file_action(&mut self, action: FileAction, path: &str) {
        let result = match action {
            FileAction::Open => {
                self.open(path);
                return;
            }
            FileAction::SaveObj => Disk.write(path, &export_obj(&self.editor.session.model)),
            FileAction::ExportSvg => {
                let (w, h) = (self.view.0.max(320.0) as u32, self.view.1.max(240.0) as u32);
                Disk.write(
                    path,
                    &render_svg(&self.editor.session.model, &self.editor.session.camera, w, h),
                )
            }
        };
        self.editor.status = match result {
            Ok(()) => format!("{} geschrieben", path),
            Err(e) => e,
        };
    }

    fn run_command(&mut self) {
        let line = std::mem::take(&mut self.command);
        self.editor.cancel();
        self.log.push(format!("> {}", line));
        match self.editor.session.run_line(&line, &mut Disk) {
            Ok(Some(m)) => self.log.push(m),
            Ok(None) => {}
            Err(e) => self.log.push(format!("Fehler: {}", e)),
        }
        self.editor.selection.clear();
    }

    /// Tastatur, solange kein Textfeld sie braucht.
    fn keyboard(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        let events = ctx.input(|i| i.events.clone());
        for event in events {
            match event {
                egui::Event::Text(t) => {
                    for c in t.chars() {
                        if c.is_ascii_digit() || ".,;-x".contains(c) && !self.measure.is_empty() || ".,-".contains(c) {
                            self.measure.push(c);
                        } else if self.measure.is_empty() {
                            let upper = c.to_ascii_uppercase();
                            if let Some(tool) = ToolKind::ALL.iter().find(|t| t.key() == upper) {
                                self.editor.set_tool(*tool);
                            } else if upper == 'Z' {
                                self.editor.session.fit();
                            }
                        }
                    }
                }
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => self.key(key, modifiers),
                _ => {}
            }
        }
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        match key {
            Key::Z if modifiers.command && modifiers.shift => self.editor.redo(),
            Key::Z if modifiers.command => self.editor.undo(),
            Key::Y if modifiers.command => self.editor.redo(),
            Key::Escape => {
                self.measure.clear();
                self.editor.cancel();
            }
            Key::Backspace => {
                self.measure.pop();
            }
            Key::Enter => {
                if !self.measure.is_empty() {
                    let text = std::mem::take(&mut self.measure);
                    self.editor.enter_value(&text);
                }
            }
            Key::Delete => self.editor.delete_selection(),
            _ => {}
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.keyboard(ctx);

        egui::TopBottomPanel::top("menu").show(ctx, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("Datei", |ui| {
                    if ui.button("Neu").clicked() {
                        self.editor.replace_model(Model::new());
                        self.editor.session.camera = Camera::default();
                    }
                    for action in [FileAction::Open, FileAction::SaveObj, FileAction::ExportSvg] {
                        if ui.button(format!("{} …", action.title())).clicked() {
                            let default = match action {
                                FileAction::Open => "",
                                FileAction::SaveObj => "modell.obj",
                                FileAction::ExportSvg => "modell.svg",
                            };
                            self.file = Some((action, default.to_string()));
                        }
                    }
                });
                ui.menu_button("Bearbeiten", |ui| {
                    if ui.button("Rückgängig (Strg+Z)").clicked() {
                        self.editor.undo();
                    }
                    if ui.button("Wiederholen (Strg+Y)").clicked() {
                        self.editor.redo();
                    }
                    if ui.button("Auswahl löschen (Entf)").clicked() {
                        self.editor.delete_selection();
                    }
                });
                ui.menu_button("Ansicht", |ui| {
                    for (name, yaw, pitch) in [
                        ("Iso", -35.0, 30.0),
                        ("Oben", 0.0, 89.0),
                        ("Vorne", 0.0, 0.0),
                        ("Rechts", -90.0, 0.0),
                        ("Hinten", 180.0, 0.0),
                        ("Links", 90.0, 0.0),
                    ] {
                        if ui.button(name).clicked() {
                            let c = &mut self.editor.session.camera;
                            c.yaw = yaw;
                            c.pitch = pitch;
                            self.editor.session.fit();
                        }
                    }
                    if ui.button("Alles zeigen (Z)").clicked() {
                        self.editor.session.fit();
                    }
                    ui.checkbox(&mut self.console_open, "Befehlszeile");
                });
            });
        });

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.editor.status);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let hint = if self.editor.value.is_empty() {
                        "Maße".to_string()
                    } else {
                        self.editor.value.clone()
                    };
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut self.measure)
                            .hint_text(hint)
                            .desired_width(120.0),
                    );
                    if field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !self.measure.is_empty() {
                        let text = std::mem::take(&mut self.measure);
                        self.editor.enter_value(&text);
                    }
                    ui.label("Maße:");
                });
            });
        });

        egui::SidePanel::left("tools").resizable(false).show(ctx, |ui| {
            ui.add_space(4.0);
            for tool in ToolKind::ALL {
                let key = if tool.key() == ' ' {
                    "Leer".to_string()
                } else {
                    tool.key().to_string()
                };
                let label = format!("{}  ({})", tool.name(), key);
                if ui
                    .selectable_label(self.editor.tool == tool, label)
                    .on_hover_text(tool.hint())
                    .clicked()
                {
                    self.editor.set_tool(tool);
                }
            }
            ui.separator();
            let m = &self.editor.session.model;
            ui.small(format!("{} Flächen\n{} Kanten", m.face_count(), m.edge_count()));
        });

        if self.console_open {
            egui::SidePanel::right("console").default_width(320.0).show(ctx, |ui| {
                ui.heading("Befehle");
                ui.small("Wie in Skripten, z. B. „rect 0 0 4 3“ oder „help“.");
                let input = ui.add(egui::TextEdit::singleline(&mut self.command).desired_width(f32::INFINITY));
                if input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    self.run_command();
                    input.request_focus();
                }
                egui::ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                    for line in &self.log {
                        ui.monospace(line);
                    }
                });
            });
        }

        if let Some((action, mut path)) = self.file.take() {
            let mut open = true;
            let mut done = false;
            egui::Window::new(action.title())
                .collapsible(false)
                .open(&mut open)
                .show(ctx, |ui| {
                    let field = ui.add(egui::TextEdit::singleline(&mut path).hint_text("Pfad zur Datei"));
                    let enter = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    if ui.button("OK").clicked() || enter {
                        done = true;
                    }
                });
            if done && !path.trim().is_empty() {
                self.run_file_action(action, path.trim());
            } else if open && !done {
                self.file = Some((action, path));
            }
        }

        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
            let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
            let rect = response.rect;
            self.view = (rect.width() as f64, rect.height() as f64);
            let camera = self.editor.session.camera;
            let pointer_at = |pos: Pos2| Pointer {
                camera: &camera,
                width: rect.width() as f64,
                height: rect.height() as f64,
                x: (pos.x - rect.min.x) as f64,
                y: (pos.y - rect.min.y) as f64,
            };

            // Kamera: mittlere Maustaste, Mausrad, Orbit- und Schwenken-Werkzeug.
            let shift = ui.input(|i| i.modifiers.shift);
            let delta = response.drag_delta();
            let (dx, dy) = (delta.x as f64, delta.y as f64);
            let tool = self.editor.tool;
            if response.dragged_by(PointerButton::Middle) {
                if shift {
                    self.editor.pan_by(dx, dy, rect.height() as f64);
                } else {
                    self.editor.orbit_by(dx, dy);
                }
            } else if response.dragged_by(PointerButton::Primary) && tool == ToolKind::Orbit {
                self.editor.orbit_by(dx, dy);
            } else if response.dragged_by(PointerButton::Primary) && tool == ToolKind::Pan {
                self.editor.pan_by(dx, dy, rect.height() as f64);
            }
            if let Some(pos) = response.hover_pos() {
                let scroll = ui.input(|i| i.smooth_scroll_delta.y) as f64;
                if scroll != 0.0 {
                    self.editor.zoom_at(&pointer_at(pos), 1.0015f64.powf(scroll));
                }
            }

            let camera = self.editor.session.camera;
            let pointer_at = |pos: Pos2| Pointer {
                camera: &camera,
                width: rect.width() as f64,
                height: rect.height() as f64,
                x: (pos.x - rect.min.x) as f64,
                y: (pos.y - rect.min.y) as f64,
            };
            if let Some(pos) = response.hover_pos() {
                if response.clicked() {
                    self.editor.click(&pointer_at(pos), shift);
                } else {
                    self.editor.hover(&pointer_at(pos));
                }
            } else if !self.editor.busy() {
                self.editor.snap = None;
                self.editor.hover_face = None;
                self.editor.hover_edge = None;
            }
            if response.secondary_clicked() {
                self.editor.cancel();
            }

            draw(&painter, rect, &self.editor, &camera);
        });
    }
}

// ----- Zeichnen -----------------------------------------------------------------

struct View<'a> {
    camera: &'a Camera,
    rect: Rect,
}

impl View<'_> {
    fn to_screen(&self, p: Vec3) -> Option<(Pos2, f64)> {
        let s = self
            .camera
            .project(p, self.rect.width() as f64, self.rect.height() as f64)?;
        Some((
            Pos2::new(self.rect.min.x + s.x as f32, self.rect.min.y + s.y as f32),
            s.depth,
        ))
    }

    fn line(&self, painter: &Painter, a: Vec3, b: Vec3, stroke: Stroke) {
        if let (Some((pa, _)), Some((pb, _))) = (self.to_screen(a), self.to_screen(b)) {
            painter.line_segment([pa, pb], stroke);
        }
    }
}

enum Item {
    Face { mesh: Mesh, outline: Vec<[Pos2; 2]> },
    Edge([Pos2; 2]),
}

fn draw(painter: &Painter, rect: Rect, editor: &Editor, camera: &Camera) {
    painter.rect_filled(rect, 0.0, Color32::from_rgb(238, 242, 246));
    let view = View { camera, rect };
    let model = editor.model();

    draw_grid(painter, &view);
    let reach = (camera.distance * 0.6).max(1.0);
    for (i, axis) in [Vec3::X, Vec3::Y, Vec3::Z].into_iter().enumerate() {
        view.line(painter, Vec3::ZERO, axis * reach, Stroke::new(1.5_f32, AXES[i]));
        view.line(
            painter,
            Vec3::ZERO,
            axis * -reach,
            Stroke::new(0.6_f32, AXES[i].gamma_multiply(0.5)),
        );
    }

    // Wie viele Flächen an jeder Kante liegen, um verdeckte Rückseiten wegzulassen.
    let mut uses: HashMap<(usize, usize), usize> = HashMap::new();
    for face in model.faces.iter().flatten() {
        for l in face.loops() {
            for i in 0..l.len() {
                let (a, b) = (l[i], l[(i + 1) % l.len()]);
                *uses.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
    }
    let count = |a: usize, b: usize| uses.get(&(a.min(b), a.max(b))).copied().unwrap_or(0);

    let eye = camera.eye();
    let (forward, right, up) = camera.basis();
    let light = (up * 0.8 + right * -0.4 - forward * 0.6).normalized();
    let mut items: Vec<(f64, Item)> = Vec::new();

    for f in model.face_ids() {
        let face = match model.face(f) {
            Some(face) => face,
            None => continue,
        };
        let n = model.face_normal(f);
        let front = (eye - model.face_center(f)).dot(n) >= 0.0;
        let closed = face
            .loops()
            .iter()
            .all(|l| (0..l.len()).all(|i| count(l[i], l[(i + 1) % l.len()]) >= 2));
        if !front && closed {
            continue;
        }
        let mut screen = HashMap::new();
        let mut depth = 0.0;
        let mut visible = true;
        for l in face.loops() {
            for &v in l {
                match view.to_screen(model.vertices[v]) {
                    Some((p, d)) => {
                        depth += d;
                        screen.insert(v, p);
                    }
                    None => visible = false,
                }
            }
        }
        if !visible || screen.is_empty() {
            continue;
        }
        let (base, normal) = if front { (FRONT, n) } else { (BACK, -n) };
        let shade = 0.62 + 0.38 * normal.dot(light).max(0.0) as f32;
        let mut color = Color32::from_rgb(
            (base[0] * shade) as u8,
            (base[1] * shade) as u8,
            (base[2] * shade) as u8,
        );
        if editor.selection.contains(&Selected::Face(f)) {
            color = tint(color, SELECTED, 0.45);
        } else if editor.hover_face == Some(f) && highlights_faces(editor.tool) {
            color = tint(color, HOVER, 0.25);
        }
        let mut mesh = Mesh::default();
        let mut index = HashMap::new();
        for tri in triangulate(model, f) {
            let mut ids = [0u32; 3];
            for (k, v) in tri.iter().enumerate() {
                ids[k] = *index.entry(*v).or_insert_with(|| {
                    mesh.colored_vertex(screen[v], color);
                    (mesh.vertices.len() - 1) as u32
                });
            }
            mesh.add_triangle(ids[0], ids[1], ids[2]);
        }
        let mut outline = Vec::new();
        for l in face.loops() {
            for i in 0..l.len() {
                outline.push([screen[&l[i]], screen[&l[(i + 1) % l.len()]]]);
            }
        }
        items.push((depth / screen.len() as f64, Item::Face { mesh, outline }));
    }

    for e in model.edge_ids() {
        if let Some(edge) = model.edge(e)
            && count(edge.a, edge.b) == 0
            && let (Some((a, da)), Some((b, db))) = (
                view.to_screen(model.vertices[edge.a]),
                view.to_screen(model.vertices[edge.b]),
            )
        {
            items.push(((da + db) * 0.5 - 1e-6, Item::Edge([a, b])));
        }
    }

    items.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    for (_, item) in items {
        match item {
            Item::Face { mesh, outline } => {
                painter.add(Shape::mesh(mesh));
                for seg in outline {
                    painter.line_segment(seg, Stroke::new(1.3_f32, EDGE));
                }
            }
            Item::Edge(seg) => {
                painter.line_segment(seg, Stroke::new(1.3_f32, EDGE));
            }
        }
    }

    // Hervorhebungen
    for s in &editor.selection {
        if let Selected::Edge(e) = s
            && let Some(edge) = model.edge(*e)
        {
            view.line(
                painter,
                model.vertices[edge.a],
                model.vertices[edge.b],
                Stroke::new(3.0_f32, SELECTED),
            );
        }
    }
    if let Some(edge) = editor.hover_edge.and_then(|e| model.edge(e))
        && highlights_faces(editor.tool)
    {
        view.line(
            painter,
            model.vertices[edge.a],
            model.vertices[edge.b],
            Stroke::new(3.0_f32, HOVER),
        );
    }

    // Gummiband und Einrasten
    let guide_color = match editor.snap.map(|s| s.kind) {
        Some(SnapKind::Axis(i)) => AXES[i],
        _ => Color32::from_rgb(20, 20, 20),
    };
    for (a, b) in &editor.guides {
        view.line(painter, *a, *b, Stroke::new(1.5_f32, guide_color));
    }
    if let Some(s) = editor.snap
        && let Some((p, _)) = view.to_screen(s.point)
    {
        let (color, radius) = match s.kind {
            SnapKind::Endpoint => (Color32::from_rgb(20, 160, 40), 5.0),
            SnapKind::Midpoint => (Color32::from_rgb(20, 170, 200), 5.0),
            SnapKind::OnEdge => (Color32::from_rgb(210, 40, 40), 4.0),
            SnapKind::OnFace => (Color32::from_rgb(40, 60, 210), 4.0),
            SnapKind::Axis(i) => (AXES[i], 4.0),
            SnapKind::OnPlane => (Color32::from_gray(90), 3.0),
        };
        painter.circle(p, radius, Color32::WHITE, Stroke::new(2.0_f32, color));
        if s.kind != SnapKind::OnPlane {
            painter.text(
                p + egui::vec2(10.0, 10.0),
                Align2::LEFT_TOP,
                s.kind.label(),
                FontId::proportional(13.0),
                color,
            );
        }
    }
    if !editor.value.is_empty()
        && editor.busy()
        && let Some((p, _)) = editor.snap.and_then(|s| view.to_screen(s.point))
    {
        painter.text(
            p + egui::vec2(10.0, -8.0),
            Align2::LEFT_BOTTOM,
            &editor.value,
            FontId::monospace(13.0),
            EDGE,
        );
    }
}

fn highlights_faces(tool: ToolKind) -> bool {
    matches!(
        tool,
        ToolKind::Select | ToolKind::Erase | ToolKind::PushPull | ToolKind::Move
    )
}

fn tint(base: Color32, with: Color32, amount: f32) -> Color32 {
    let mix = |a: u8, b: u8| (a as f32 * (1.0 - amount) + b as f32 * amount) as u8;
    Color32::from_rgb(
        mix(base.r(), with.r()),
        mix(base.g(), with.g()),
        mix(base.b(), with.b()),
    )
}

/// Ein Raster auf der Grundebene, dessen Weite zur Entfernung passt.
fn draw_grid(painter: &Painter, view: &View) {
    let c = view.camera;
    let step = 10f64.powf((c.distance / 4.0).log10().floor()).max(0.01);
    let half = (c.distance * 1.5 / step).ceil() as i64;
    let center = Vec3::new(
        (c.target.x / step).round() * step,
        (c.target.y / step).round() * step,
        0.0,
    );
    let stroke = Stroke::new(0.5_f32, Color32::from_rgb(215, 222, 230));
    let extent = half as f64 * step;
    for k in -half..=half {
        let o = k as f64 * step;
        view.line(
            painter,
            center + Vec3::new(o, -extent, 0.0),
            center + Vec3::new(o, extent, 0.0),
            stroke,
        );
        view.line(
            painter,
            center + Vec3::new(-extent, o, 0.0),
            center + Vec3::new(extent, o, 0.0),
            stroke,
        );
    }
}

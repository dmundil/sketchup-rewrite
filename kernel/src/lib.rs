//! Geometrie-Kern eines 3D-Modellierers mit Drücken/Ziehen.
//!
//! Die Dateien sind im Rust-Dialekt von Rattle geschrieben (`.rs`). Rattle
//! übersetzt sie und beweist sie speichersicher; siehe README.

pub mod camera;
pub mod math;
pub mod model;
pub mod obj;
pub mod render;
pub mod script;

pub use camera::Camera;
pub use math::Vec3;
pub use model::Model;

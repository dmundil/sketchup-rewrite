//! Geometrie-Kern eines 3D-Modellierers mit Drücken/Ziehen.

pub mod camera;
pub mod math;
pub mod model;
pub mod obj;
pub mod pick;
pub mod render;
pub mod script;
pub mod triangulate;

pub use camera::Camera;
pub use math::Vec3;
pub use model::Model;

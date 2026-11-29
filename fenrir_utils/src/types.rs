//! Plain data types the games and tools share.

mod camera_2d;
mod fcolor;
mod frect;
mod icircle;
mod irect;

pub use camera_2d::Camera2D;
pub use fcolor::FColor;
pub use frect::FRect;
pub use icircle::ICircle;
pub use irect::IRect;

#[cfg(test)]
#[path = "types/vectors_tests.rs"]
mod vectors_tests;

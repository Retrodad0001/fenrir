//! The `Camera2D` type, a 2D camera.

use glam::IVec2;

/// A 2D camera: the world corner it looks at and how far it zooms in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera2D {
    /// The world position at the top left corner of the screen.
    pub corner: IVec2,
    /// How many screen pixels one world unit takes.
    pub zoom_factor: f32,
}

impl Camera2D {
    /// Creates a camera.
    ///
    /// # Panics
    ///
    /// Panics when the zoom factor is not greater than 0.
    #[must_use]
    pub fn new(corner: IVec2, zoom_factor: f32) -> Self {
        assert!(
            zoom_factor > 0.0,
            "the zoom factor of a camera is {zoom_factor}, which is not greater than 0"
        );

        Self {
            corner,
            zoom_factor,
        }
    }
}

#[cfg(test)]
#[path = "camera_2d_tests.rs"]
mod tests;

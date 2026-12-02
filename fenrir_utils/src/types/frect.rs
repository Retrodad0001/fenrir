//! The `FRect` type, a rectangle with float coordinates.

/// A rectangle with float coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FRect {
    /// The left edge.
    pub x: f32,
    /// The top edge.
    pub y: f32,
    /// The width.
    pub w: f32,
    /// The height.
    pub h: f32,
}

impl FRect {
    /// Creates a rectangle.
    ///
    /// # Panics
    ///
    /// Panics when the width or the height is negative.
    #[must_use]
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        assert!(
            w >= 0.0 && h >= 0.0,
            "the size of a rect is {w} by {h}, which is negative"
        );

        Self { x, y, w, h }
    }
}

#[cfg(test)]
#[path = "frect_tests.rs"]
mod tests;

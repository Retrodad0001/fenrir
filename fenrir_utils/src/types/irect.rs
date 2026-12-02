//! The `IRect` type, a rectangle with integer coordinates.

/// A rectangle with integer coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct IRect {
    /// The left edge.
    pub x: i32,
    /// The top edge.
    pub y: i32,
    /// The width.
    pub w: i32,
    /// The height.
    pub h: i32,
}

impl IRect {
    /// Creates a rectangle.
    ///
    /// # Panics
    ///
    /// Panics when the width or the height is negative.
    #[must_use]
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        assert!(
            w >= 0 && h >= 0,
            "the size of a rect is {w} by {h}, which is negative"
        );

        Self { x, y, w, h }
    }
}

#[cfg(test)]
#[path = "irect_tests.rs"]
mod tests;

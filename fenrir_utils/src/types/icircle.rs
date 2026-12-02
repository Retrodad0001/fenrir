//! The `ICircle` type, a circle with integer coordinates.

use glam::IVec2;

/// A circle with integer coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ICircle {
    /// The center.
    pub center: IVec2,
    /// The radius.
    pub radius: i32,
}

impl ICircle {
    /// Creates a circle.
    ///
    /// # Panics
    ///
    /// Panics when the radius is negative.
    #[must_use]
    pub fn new(center: IVec2, radius: i32) -> Self {
        assert!(
            radius >= 0,
            "the radius of a circle is {radius}, which is negative"
        );

        Self { center, radius }
    }
}

#[cfg(test)]
#[path = "icircle_tests.rs"]
mod tests;

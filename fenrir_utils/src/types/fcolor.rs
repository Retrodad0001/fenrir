//! The `FColor` type, a color with float channels.

use bytemuck::{Pod, Zeroable};

/// A color with red, green, blue and alpha channels between 0 and 1.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct FColor {
    /// The red channel.
    pub r: f32,
    /// The green channel.
    pub g: f32,
    /// The blue channel.
    pub b: f32,
    /// The alpha channel.
    pub a: f32,
}

impl FColor {
    /// Creates a color.
    ///
    /// # Panics
    ///
    /// Panics when a channel is not between 0 and 1.
    #[must_use]
    pub fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        let channel_is_valid = |channel: f32| (0.0..=1.0).contains(&channel);
        assert!(
            channel_is_valid(r)
                && channel_is_valid(g)
                && channel_is_valid(b)
                && channel_is_valid(a),
            "the channels of a color are {r}, {g}, {b} and {a}, which are not all between 0 and 1"
        );

        Self { r, g, b, a }
    }
}

#[cfg(test)]
#[path = "fcolor_tests.rs"]
mod tests;

//! The uniform data the shaders of asteroid syndicate read.

use bytemuck::{Pod, Zeroable};
use glam::Mat4;

use crate::effect_analog::AnalogEffect;

/// The uniform block of the sprite vertex shader.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct ShaderSpriteVertex {
    /// The matrix from the world to the screen.
    pub(crate) mvp: Mat4,
}

impl ShaderSpriteVertex {
    /// Creates the uniform block of the sprite vertex shader.
    #[must_use]
    pub(crate) const fn new(mvp: Mat4) -> Self {
        Self { mvp }
    }
}

/// The uniform block of the analog fragment shader.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct ShaderAnalogFragment {
    /// How strong every part of the analog tv look is.
    pub(crate) effect: AnalogEffect,
    /// The seconds since the game started.
    pub(crate) seconds: f32,
    /// Padding to a multiple of 16 bytes.
    pub(crate) padding: [f32; 1],
}

impl ShaderAnalogFragment {
    /// Creates the uniform block of the analog fragment shader.
    ///
    /// # Panics
    ///
    /// Panics when the seconds are negative.
    #[must_use]
    pub(crate) fn new(effect: AnalogEffect, seconds: f32) -> Self {
        assert!(
            seconds >= 0.0,
            "the seconds of the analog fragment shader are {seconds}, which is negative"
        );

        Self {
            effect,
            seconds,
            padding: [0.0],
        }
    }
}

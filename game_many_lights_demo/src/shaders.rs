//! The uniform data the shaders of the demo read.

use bytemuck::{Pod, Zeroable};
use glam::Mat4;

/// The uniform block of the light vertex shader.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct ShaderLightVertex {
    /// The matrix from the world to the screen.
    pub(crate) mvp: Mat4,
}

impl ShaderLightVertex {
    /// Creates the uniform block of the light vertex shader.
    #[must_use]
    pub(crate) const fn new(mvp: Mat4) -> Self {
        Self { mvp }
    }
}

/// The uniform block of the light fragment shader.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct ShaderLightFragment {
    /// How many directions the shadow map of a light holds.
    pub(crate) direction_count: u32,
    /// The row of the shadow map of the first light of the list.
    pub(crate) first_row: u32,
    /// The cosine of half the beam of the lights, or -1 for lights that shine all around.
    pub(crate) beam_cosine: f32,
    /// Padding to a multiple of 16 bytes.
    pub(crate) padding: f32,
}

impl ShaderLightFragment {
    /// Creates the uniform block of the light fragment shader.
    ///
    /// # Panics
    ///
    /// Panics when the beam cosine is not between -1 and 1.
    #[must_use]
    pub(crate) fn new(direction_count: u32, first_row: u32, beam_cosine: f32) -> Self {
        assert!(
            (-1.0..=1.0).contains(&beam_cosine),
            "the cosine of a beam is {beam_cosine}, which is not between -1 and 1"
        );

        Self {
            direction_count,
            first_row,
            beam_cosine,
            padding: 0.0,
        }
    }
}

/// The uniform block of the lighting vertex shader, which reads none.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub(crate) struct ShaderLightingVertex {}

/// The uniform block of the lighting fragment shader.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct ShaderLightingFragment {
    /// The ambient light that lights the whole floor, between 0 and 1.
    pub(crate) light: f32,
    /// Padding to a multiple of 16 bytes.
    pub(crate) padding: [f32; 3],
}

impl ShaderLightingFragment {
    /// Creates the uniform block of the lighting fragment shader.
    ///
    /// # Panics
    ///
    /// Panics when the ambient light is not between 0 and 1.
    #[must_use]
    pub(crate) fn new(light: f32) -> Self {
        assert!(
            (0.0..=1.0).contains(&light),
            "the ambient light is {light}, which is not between 0 and 1"
        );

        Self {
            light,
            padding: [0.0; 3],
        }
    }
}

/// The uniform block of the shadow map compute shader.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct ShaderShadowMapCompute {
    /// How many lights the list holds.
    pub(crate) light_count: u32,
    /// How many directions the shadow map of a light holds.
    pub(crate) direction_count: u32,
    /// The length of a step of a ray in pixels.
    pub(crate) step: f32,
    /// The row of the shadow map of the first light of the list.
    pub(crate) first_row: u32,
    /// The cosine of half the beam of the lights, or -1 for lights that shine all around.
    pub(crate) beam_cosine: f32,
    /// Padding to a multiple of 16 bytes.
    pub(crate) padding: [f32; 3],
}

impl ShaderShadowMapCompute {
    /// Creates the uniform block of the shadow map compute shader.
    ///
    /// # Panics
    ///
    /// Panics when the step is not greater than 0 or the beam cosine is not between -1 and 1.
    #[must_use]
    pub(crate) fn new(
        light_count: u32,
        direction_count: u32,
        step: f32,
        first_row: u32,
        beam_cosine: f32,
    ) -> Self {
        assert!(
            step > 0.0,
            "the step of the shadow map is {step}, which is not greater than 0"
        );

        assert!(
            (-1.0..=1.0).contains(&beam_cosine),
            "the cosine of a beam is {beam_cosine}, which is not between -1 and 1"
        );

        Self {
            light_count,
            direction_count,
            step,
            first_row,
            beam_cosine,
            padding: [0.0; 3],
        }
    }
}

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

/// The uniform block of the sprite fragment shader, which reads none.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub(crate) struct ShaderSpriteFragment {}

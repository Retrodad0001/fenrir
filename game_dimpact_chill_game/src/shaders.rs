//! The uniform data the shaders of dimpact chill game read.

use bytemuck::{Pod, Zeroable};
use glam::Mat4;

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

/// The uniform block of the shake vertex shader. The WGSL interface starts every uniform block
/// with `mvp` and then `time`, so the block carries the identity matrix before the time and the
/// shake of the Odin block.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(crate) struct ShaderShakeVertex {
    /// The identity matrix, as the shader draws the frame on the whole screen.
    pub(crate) mvp: Mat4,
    /// The seconds since the game started.
    pub(crate) time: f32,
    /// How strong the frame shakes.
    pub(crate) shake: f32,
    /// Padding to a multiple of 16 bytes.
    pub(crate) padding: [f32; 2],
}

impl Default for ShaderShakeVertex {
    fn default() -> Self {
        Self {
            mvp: Mat4::IDENTITY,
            time: 0.0,
            shake: 0.0,
            padding: [0.0; 2],
        }
    }
}

impl ShaderShakeVertex {
    /// Creates the uniform block of the shake vertex shader.
    ///
    /// # Panics
    ///
    /// Panics when the time or the shake is negative.
    #[must_use]
    pub(crate) fn new(time: f32, shake: f32) -> Self {
        assert!(
            time >= 0.0 && shake >= 0.0,
            "the time {time} and the shake {shake} of the shake vertex shader are not both 0 or more"
        );

        Self {
            mvp: Mat4::IDENTITY,
            time,
            shake,
            padding: [0.0; 2],
        }
    }
}

//! The uniform data the shaders of pong read.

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

/// The uniform block of the sprites vertex shader, which shakes and blooms the sprites.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct ShaderSpritesVertex {
    /// The matrix from the world to the screen.
    pub(crate) mvp: Mat4,
    /// The seconds since the game started.
    pub(crate) time: f32,
    /// How strong the sprites shake, between 0 and 1.
    pub(crate) shake_strength: f32,
    /// How strong the sprites bloom, between 0 and 1.
    pub(crate) bloom_strength: f32,
    /// Padding to a multiple of 16 bytes.
    pub(crate) padding: [f32; 1],
}

impl ShaderSpritesVertex {
    /// Creates the uniform block of the sprites vertex shader.
    ///
    /// # Panics
    ///
    /// Panics when the time, the shake strength or the bloom strength is negative.
    #[must_use]
    pub(crate) fn new(mvp: Mat4, time: f32, shake_strength: f32, bloom_strength: f32) -> Self {
        assert!(
            time >= 0.0 && shake_strength >= 0.0 && bloom_strength >= 0.0,
            "the sprites vertex shader with time {time}, shake strength {shake_strength} and bloom strength {bloom_strength} has a negative value"
        );

        Self {
            mvp,
            time,
            shake_strength,
            bloom_strength,
            padding: [0.0],
        }
    }
}

/// The uniform block of the wave vertex shader.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct ShaderWaveVertex {
    /// The matrix from the world to the screen.
    pub(crate) mvp: Mat4,
    /// The seconds since the game started.
    pub(crate) time: f32,
    /// Padding to a multiple of 16 bytes.
    pub(crate) padding: [f32; 3],
}

impl ShaderWaveVertex {
    /// Creates the uniform block of the wave vertex shader.
    ///
    /// # Panics
    ///
    /// Panics when the time is negative.
    #[must_use]
    pub(crate) fn new(mvp: Mat4, time: f32) -> Self {
        assert!(
            time >= 0.0,
            "the time of the wave vertex shader is {time}, which is negative"
        );

        Self {
            mvp,
            time,
            padding: [0.0; 3],
        }
    }
}

/// The uniform block of the old tv vertex shader.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct ShaderOldTvVertex {
    /// The matrix from the projection to the screen.
    pub(crate) mvp: Mat4,
    /// The seconds since the game started.
    pub(crate) time: f32,
    /// Padding to a multiple of 16 bytes.
    pub(crate) padding: [f32; 3],
}

impl ShaderOldTvVertex {
    /// Creates the uniform block of the old tv vertex shader.
    ///
    /// # Panics
    ///
    /// Panics when the time is negative.
    #[must_use]
    pub(crate) fn new(mvp: Mat4, time: f32) -> Self {
        assert!(
            time >= 0.0,
            "the time of the old tv vertex shader is {time}, which is negative"
        );

        Self {
            mvp,
            time,
            padding: [0.0; 3],
        }
    }
}

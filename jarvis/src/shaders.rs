//! The uniform data the shaders of jarvis read.

use bytemuck::{Pod, Zeroable};
use glam::Mat4;

/// The uniform block of the wave vertex shader.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct ShaderWaveVertex {
    /// The matrix from the projection to the screen.
    pub(crate) mvp: Mat4,
    /// The seconds since jarvis started.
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

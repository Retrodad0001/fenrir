//! The analog tv look the play scene is drawn with.

use bytemuck::{Pod, Zeroable};

/// How strong every part of the analog tv look is.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct AnalogEffect {
    /// How much the screen bulges.
    pub(crate) curvature: f32,
    /// How dark the scanlines are, between 0 and 1.
    pub(crate) scanlines: f32,
    /// How far the red and the blue drift apart, in texels.
    pub(crate) chromatic_shift: f32,
    /// How strong the phosphor mask is, between 0 and 1.
    pub(crate) mask: f32,
    /// How far the lines wobble, in texels.
    pub(crate) jitter: f32,
    /// How strong the noise is.
    pub(crate) noise: f32,
    /// How far the colors bleed to the right, in texels.
    pub(crate) bleed: f32,
    /// How strong the bright parts glow.
    pub(crate) glow: f32,
    /// How dark the edges of the screen get, between 0 and 1.
    pub(crate) blackout: f32,
    /// How strong the rolling band is, between 0 and 1.
    pub(crate) rolling_band: f32,
}

impl AnalogEffect {
    /// Creates an analog tv look.
    ///
    /// # Panics
    ///
    /// Panics when a strength is below 0, or the scanline, mask, blackout or rolling band
    /// strength is above 1.
    #[must_use]
    #[expect(
        clippy::too_many_arguments,
        reason = "same parameters as the Odin procedure"
    )]
    pub(crate) fn new(
        curvature: f32,
        scanlines: f32,
        chromatic_shift: f32,
        mask: f32,
        jitter: f32,
        noise: f32,
        bleed: f32,
        glow: f32,
        blackout: f32,
        rolling_band: f32,
    ) -> Self {
        assert!(
            curvature >= 0.0
                && (0.0..=1.0).contains(&scanlines)
                && chromatic_shift >= 0.0
                && (0.0..=1.0).contains(&mask)
                && jitter >= 0.0
                && noise >= 0.0
                && bleed >= 0.0
                && glow >= 0.0
                && (0.0..=1.0).contains(&blackout)
                && (0.0..=1.0).contains(&rolling_band),
            "the analog effect with curvature {curvature}, scanlines {scanlines}, chromatic shift {chromatic_shift}, mask {mask}, jitter {jitter}, noise {noise}, bleed {bleed}, glow {glow}, blackout {blackout} and rolling band {rolling_band} has a strength below 0, or a scanline, mask, blackout or rolling band strength above 1"
        );

        Self {
            curvature,
            scanlines,
            chromatic_shift,
            mask,
            jitter,
            noise,
            bleed,
            glow,
            blackout,
            rolling_band,
        }
    }
}

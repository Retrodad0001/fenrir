//! The atlas of `many_lights_demo` and the sprite frames it holds, written by jarvis.

/// The sprite frames of the atlas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AtlasSpriteKind {
    /// Frame 0 of the sprite `ball`.
    Ball0,
    /// Frame 0 of the sprite `paddle`.
    Paddle0,
}

/// Every sprite frame of the atlas, in the order of the enum.
pub(crate) const ATLAS_SPRITE_KINDS: [AtlasSpriteKind; 2] =
    [AtlasSpriteKind::Ball0, AtlasSpriteKind::Paddle0];

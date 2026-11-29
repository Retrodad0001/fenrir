//! The atlas file of `pong` and where its sprite frames lie, written by jarvis.

use fenrir_utils::types::FRect;

use crate::atlas_generated::AtlasSpriteKind;

/// The file of the atlas in the pack.
pub(crate) const ATLAS_FILE: &str = "graphics/atlas1.png";

/// Returns the rectangle of a sprite frame in the atlas.
pub(crate) fn frame_of_sprite(sprite: AtlasSpriteKind) -> FRect {
    match sprite {
        AtlasSpriteKind::Ball0 => FRect::new(0.0, 0.0, 32.0, 32.0),
        AtlasSpriteKind::Icon0 => FRect::new(33.0, 0.0, 64.0, 64.0),
        AtlasSpriteKind::Paddle0 => FRect::new(98.0, 0.0, 32.0, 200.0),
    }
}

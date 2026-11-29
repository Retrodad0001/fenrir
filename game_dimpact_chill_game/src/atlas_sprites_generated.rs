//! The atlas file of `dimpact_chill_game` and where its sprite frames lie, written by jarvis.

use fenrir_utils::types::FRect;

use crate::atlas_generated::AtlasSpriteKind;

/// The file of the atlas in the pack.
pub(crate) const ATLAS_FILE: &str = "graphics/atlas1.png";

/// Returns the rectangle of a sprite frame in the atlas.
pub(crate) fn frame_of_sprite(sprite: AtlasSpriteKind) -> FRect {
    match sprite {
        AtlasSpriteKind::Bat0 => FRect::new(0.0, 0.0, 16.0, 16.0),
        AtlasSpriteKind::Bomb0 => FRect::new(17.0, 0.0, 16.0, 16.0),
        AtlasSpriteKind::BreakableWall0 => FRect::new(34.0, 0.0, 16.0, 16.0),
        AtlasSpriteKind::Collider0 => FRect::new(51.0, 0.0, 16.0, 16.0),
        AtlasSpriteKind::Door0 => FRect::new(68.0, 0.0, 16.0, 16.0),
        AtlasSpriteKind::Explosion0 => FRect::new(85.0, 0.0, 16.0, 16.0),
        AtlasSpriteKind::Fill0 => FRect::new(102.0, 0.0, 4.0, 4.0),
        AtlasSpriteKind::Life0 => FRect::new(107.0, 0.0, 16.0, 16.0),
        AtlasSpriteKind::Line0 => FRect::new(124.0, 0.0, 4.0, 4.0),
        AtlasSpriteKind::Necromancer0 => FRect::new(129.0, 0.0, 16.0, 16.0),
        AtlasSpriteKind::Player1_0 => FRect::new(146.0, 0.0, 16.0, 16.0),
        AtlasSpriteKind::Skeleton0 => FRect::new(163.0, 0.0, 16.0, 16.0),
        AtlasSpriteKind::Slime0 => FRect::new(180.0, 0.0, 16.0, 16.0),
        AtlasSpriteKind::UnbreakableWall0 => FRect::new(197.0, 0.0, 16.0, 16.0),
    }
}

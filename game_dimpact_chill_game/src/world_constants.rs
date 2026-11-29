//! The constants of the world: the last level and the size of a tile.

use fenrir_utils::math::METER;

/// The last level of the game.
pub(crate) const LEVEL_MAX: i32 = 40;
/// The size of a tile of the level in world units: 0.16 meters.
pub(crate) const TILE_SIZE: i32 = 16 * METER / 100;

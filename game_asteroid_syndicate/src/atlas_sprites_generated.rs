//! The atlas file of `asteroid_syndicate` and where its sprite frame lies, written by jarvis.

use fenrir_utils::types::FRect;

/// The file of the atlas in the pack.
pub(crate) const ATLAS_FILE: &str = "graphics/atlas1.png";

/// The rectangle of the one sprite frame, `AsteroidSmall0`, in the atlas.
pub(crate) const FRAME_OF_ASTEROID_SMALL_0: FRect = FRect {
    x: 0.0,
    y: 0.0,
    w: 32.0,
    h: 32.0,
};

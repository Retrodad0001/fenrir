//! The atlas of `dimpact_chill_game` and the sprite frames it holds, written by jarvis.

/// The sprite frames of the atlas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AtlasSpriteKind {
    /// Frame 0 of the sprite `bat`.
    Bat0,
    /// Frame 0 of the sprite `bomb`.
    Bomb0,
    /// Frame 0 of the sprite `breakable_wall`.
    BreakableWall0,
    /// Frame 0 of the sprite `collider`.
    Collider0,
    /// Frame 0 of the sprite `door`.
    Door0,
    /// Frame 0 of the sprite `explosion`.
    Explosion0,
    /// Frame 0 of the sprite `fill`.
    Fill0,
    /// Frame 0 of the sprite `life`.
    Life0,
    /// Frame 0 of the sprite `line`.
    Line0,
    /// Frame 0 of the sprite `necromancer`.
    Necromancer0,
    /// Frame 0 of the sprite `player_1`.
    Player1_0,
    /// Frame 0 of the sprite `skeleton`.
    Skeleton0,
    /// Frame 0 of the sprite `slime`.
    Slime0,
    /// Frame 0 of the sprite `unbreakable_wall`.
    UnbreakableWall0,
}

/// Every sprite frame of the atlas, in the order of the enum.
pub(crate) const ATLAS_SPRITE_KINDS: [AtlasSpriteKind; 14] = [
    AtlasSpriteKind::Bat0,
    AtlasSpriteKind::Bomb0,
    AtlasSpriteKind::BreakableWall0,
    AtlasSpriteKind::Collider0,
    AtlasSpriteKind::Door0,
    AtlasSpriteKind::Explosion0,
    AtlasSpriteKind::Fill0,
    AtlasSpriteKind::Life0,
    AtlasSpriteKind::Line0,
    AtlasSpriteKind::Necromancer0,
    AtlasSpriteKind::Player1_0,
    AtlasSpriteKind::Skeleton0,
    AtlasSpriteKind::Slime0,
    AtlasSpriteKind::UnbreakableWall0,
];

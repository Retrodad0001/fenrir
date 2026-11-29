//! The atlas of `dimpact_chill_game` and the sprite frames it holds, written by jarvis.

/// The sprite frames of the atlas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AtlasSpriteKind {
    Bat0,
    Bomb0,
    BreakableWall0,
    Collider0,
    Door0,
    Explosion0,
    Fill0,
    Life0,
    Line0,
    Necromancer0,
    Player1_0,
    Skeleton0,
    Slime0,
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

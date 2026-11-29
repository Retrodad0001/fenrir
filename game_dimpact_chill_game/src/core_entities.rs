//! The entities of the world: the player, the enemies, the bombs and their explosions, the
//! particles of a blast, the walls, the door and the pickups.

use fenrir_utils::types::IRect;
use glam::IVec2;

use crate::scene_game::{BLAST_ARM_COUNT, PATH_MAX, calculate_collider_of_size_in_cell};
use crate::world_constants::TILE_SIZE;

/// How many enemy kinds there are.
pub(crate) const ENEMY_KIND_COUNT: usize = 4;
/// Every enemy kind, in the order of the enum.
pub(crate) const ENEMY_KINDS: [EnemyKind; ENEMY_KIND_COUNT] = [
    EnemyKind::Slime,
    EnemyKind::Skeleton,
    EnemyKind::Necromancer,
    EnemyKind::Bat,
];
/// How many pickup kinds there are.
pub(crate) const PICKUP_KIND_COUNT: usize = 2;
/// Every pickup kind, in the order of the enum.
pub(crate) const PICKUP_KINDS: [PickupKind; PICKUP_KIND_COUNT] =
    [PickupKind::Bomb, PickupKind::Life];

/// A bomb on a cell, its fuse and the arms of its blast.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Bomb {
    /// The cell of the bomb.
    pub(crate) cell: IVec2,
    /// The ticks until the bomb explodes.
    pub(crate) fuse_tick: i32,
    /// The fuse of the next tick.
    pub(crate) fuse_tick_next: i32,
    /// Whether the bomb is lit.
    pub(crate) lit: bool,
    /// Whether the bomb is lit in the next tick.
    pub(crate) lit_next: bool,
    /// The lengths of the arms of the blast, up, down, left and right.
    pub(crate) blast_arms: [i32; BLAST_ARM_COUNT],
}

impl Bomb {
    /// Creates a bomb.
    ///
    /// # Panics
    ///
    /// Panics when the fuse tick is negative.
    #[must_use]
    pub(crate) fn new(cell: IVec2, fuse_tick: i32, lit: bool) -> Self {
        assert!(
            fuse_tick >= 0,
            "the fuse tick of a bomb is {fuse_tick}, which is negative"
        );

        Self {
            cell,
            fuse_tick,
            fuse_tick_next: fuse_tick,
            lit,
            lit_next: lit,
            blast_arms: [0; BLAST_ARM_COUNT],
        }
    }
}

/// The door of a level and whether it shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Door {
    /// The cell of the door.
    pub(crate) cell: IVec2,
    /// Whether the door shows.
    pub(crate) visible: bool,
}

impl Door {
    /// Creates a door.
    #[must_use]
    pub(crate) const fn new(cell: IVec2, visible: bool) -> Self {
        Self { cell, visible }
    }
}

/// An enemy, its state and the path it walks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Enemy {
    /// The kind of the enemy.
    pub(crate) kind: EnemyKind,
    /// Where the enemy is.
    pub(crate) collider: IRect,
    /// Where the enemy is after its move in this tick.
    pub(crate) collider_moved: IRect,
    /// The velocity of the enemy.
    pub(crate) velocity: IVec2,
    /// The cell the enemy walks to.
    pub(crate) target_cell: IVec2,
    /// The cell the enemy walks to in the next tick.
    pub(crate) target_cell_next: IVec2,
    /// The speed of the enemy in meters per second.
    pub(crate) max_speed: i32,
    /// Whether the enemy is alive.
    pub(crate) alive: bool,
    /// Whether the enemy is alive in the next tick.
    pub(crate) alive_next: bool,
    /// The hits the enemy takes before it dies.
    pub(crate) hits_left: i32,
    /// The hits left in the next tick.
    pub(crate) hits_left_next: i32,
    /// The ticks until a necromancer summons the next bat.
    pub(crate) ticks_until_the_next_bat: i32,
    /// The tick of the animation.
    pub(crate) animation_tick: i32,
    /// The tick of the animation in the next tick.
    pub(crate) animation_tick_next: i32,
    /// Whether the enemy stands or walks.
    pub(crate) state_kind: EnemyStateKind,
    /// The state of the next tick.
    pub(crate) state_kind_next: EnemyStateKind,
    /// The state of the next tick once its path is known.
    pub(crate) state_kind_settled: EnemyStateKind,
    /// The ticks the enemy has been in its state.
    pub(crate) state_tick: i32,
    /// The state tick of the next tick.
    pub(crate) state_tick_next: i32,
    /// The step of the path the enemy walks to.
    pub(crate) path_step: usize,
    /// The path step of the next tick.
    pub(crate) path_step_next: usize,
    /// The cells of the path.
    pub(crate) path: [IVec2; PATH_MAX],
    /// How many cells of the path are used.
    pub(crate) path_length: usize,
}

impl Default for Enemy {
    fn default() -> Self {
        Self {
            kind: EnemyKind::Slime,
            collider: IRect::default(),
            collider_moved: IRect::default(),
            velocity: IVec2::ZERO,
            target_cell: IVec2::ZERO,
            target_cell_next: IVec2::ZERO,
            max_speed: 0,
            alive: false,
            alive_next: false,
            hits_left: 0,
            hits_left_next: 0,
            ticks_until_the_next_bat: 0,
            animation_tick: 0,
            animation_tick_next: 0,
            state_kind: EnemyStateKind::Idle,
            state_kind_next: EnemyStateKind::Idle,
            state_kind_settled: EnemyStateKind::Idle,
            state_tick: 0,
            state_tick_next: 0,
            path_step: 0,
            path_step_next: 0,
            path: [IVec2::ZERO; PATH_MAX],
            path_length: 0,
        }
    }
}

impl Enemy {
    /// Creates an enemy that has the hits of its kind and the spawn ticks of a necromancer.
    ///
    /// # Panics
    ///
    /// Panics when the animation tick or the state tick is negative.
    #[must_use]
    #[expect(
        clippy::too_many_arguments,
        reason = "same parameters as the Odin procedure"
    )]
    pub(crate) fn new(
        kind: EnemyKind,
        collider: IRect,
        velocity: IVec2,
        alive: bool,
        animation_tick: i32,
        state_kind: EnemyStateKind,
        state_tick: i32,
        path_step: usize,
        target_cell: IVec2,
        max_speed: i32,
        enemy_hits_to_die: [i32; ENEMY_KIND_COUNT],
        necromancer_spawn_ticks: i32,
    ) -> Self {
        assert!(
            animation_tick >= 0 && state_tick >= 0,
            "the animation tick {animation_tick}, state tick {state_tick} and path step {path_step} of an enemy are not all 0 or more"
        );

        let hits_to_die = *read_of_enemy_kind(&enemy_hits_to_die, kind);
        Self {
            kind,
            collider,
            collider_moved: collider,
            velocity,
            target_cell,
            target_cell_next: target_cell,
            max_speed,
            alive,
            alive_next: alive,
            hits_left: hits_to_die,
            hits_left_next: hits_to_die,
            ticks_until_the_next_bat: necromancer_spawn_ticks,
            animation_tick,
            animation_tick_next: animation_tick,
            state_kind,
            state_kind_next: state_kind,
            state_kind_settled: state_kind,
            state_tick,
            state_tick_next: state_tick,
            path_step,
            path_step_next: path_step,
            path: [IVec2::ZERO; PATH_MAX],
            path_length: 0,
        }
    }
}

/// Creates an enemy that stands idle on the center of a cell.
#[must_use]
pub(crate) fn create_enemy_in_cell(
    enemy_kind: EnemyKind,
    cell: IVec2,
    enemy_size: i32,
    enemy_max_speed: i32,
    enemy_hits_to_die: [i32; ENEMY_KIND_COUNT],
    necromancer_spawn_ticks: i32,
    tile_size: i32,
) -> Enemy {
    let irect = calculate_collider_of_size_in_cell(cell, enemy_size, tile_size);

    Enemy::new(
        enemy_kind,
        irect,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Idle,
        0,
        0,
        cell,
        enemy_max_speed,
        enemy_hits_to_die,
        necromancer_spawn_ticks,
    )
}

/// The kinds of the enemies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum EnemyKind {
    /// A slime, which wanders.
    #[default]
    Slime,
    /// A skeleton, which chases the player within its range.
    Skeleton,
    /// A necromancer, which summons bats.
    Necromancer,
    /// A bat, which flies toward the player.
    Bat,
}

/// Returns the value of an enemy kind in an array with a value per enemy kind.
#[must_use]
pub(crate) const fn read_of_enemy_kind<T>(
    values: &[T; ENEMY_KIND_COUNT],
    enemy_kind: EnemyKind,
) -> &T {
    match enemy_kind {
        EnemyKind::Slime => &values[0],
        EnemyKind::Skeleton => &values[1],
        EnemyKind::Necromancer => &values[2],
        EnemyKind::Bat => &values[3],
    }
}

/// Whether an enemy stands or walks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum EnemyStateKind {
    /// The enemy stands.
    #[default]
    Idle,
    /// The enemy walks its path.
    Moving,
}

/// The explosion of a bomb, which shows on the cells of its blast for a while.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Explosion {
    /// The cell of the bomb.
    pub(crate) cell: IVec2,
    /// The lengths of the arms of the blast, up, down, left and right.
    pub(crate) arms: [i32; BLAST_ARM_COUNT],
    /// The ticks the explosion still shows.
    pub(crate) ticks_left: i32,
}

impl Explosion {
    /// Creates an explosion.
    ///
    /// # Panics
    ///
    /// Panics when the ticks left are negative.
    #[must_use]
    pub(crate) fn new(cell: IVec2, arms: [i32; BLAST_ARM_COUNT], ticks_left: i32) -> Self {
        assert!(
            ticks_left >= 0,
            "the ticks left of an explosion are {ticks_left}, which is negative"
        );

        Self {
            cell,
            arms,
            ticks_left,
        }
    }
}

/// A particle a blast throws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Particle {
    /// Where the particle is.
    pub(crate) place: IVec2,
    /// The direction it flies in.
    pub(crate) direction: IVec2,
    /// Its speed in meters per second.
    pub(crate) current_speed: i32,
    /// Its angle.
    pub(crate) angle: i32,
    /// How far it turns per tick.
    pub(crate) spin: i32,
    /// Its size.
    pub(crate) size: i32,
    /// The ticks it still lives.
    pub(crate) ticks_left: i32,
    /// The ticks it lives in all.
    pub(crate) ticks_total: i32,
}

impl Particle {
    /// Creates a particle that lives its whole life.
    ///
    /// # Panics
    ///
    /// Panics when the speed, the size or the ticks total are negative.
    #[must_use]
    pub(crate) fn new(
        place: IVec2,
        direction: IVec2,
        speed_meter_per_sec: i32,
        angle: i32,
        spin: i32,
        size: i32,
        ticks_total: i32,
    ) -> Self {
        assert!(
            speed_meter_per_sec >= 0 && size >= 0 && ticks_total >= 0,
            "the speed {speed_meter_per_sec}, size {size} and ticks total {ticks_total} of a particle are not all 0 or more"
        );

        Self {
            place,
            direction,
            current_speed: speed_meter_per_sec,
            angle,
            spin,
            size,
            ticks_left: ticks_total,
            ticks_total,
        }
    }
}

/// A pickup hidden under a wall.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Pickup {
    /// The kind of the pickup.
    pub(crate) kind: PickupKind,
    /// The cell of the pickup.
    pub(crate) cell: IVec2,
    /// Whether the pickup shows.
    pub(crate) visible: bool,
}

impl Pickup {
    /// Creates a pickup.
    #[must_use]
    pub(crate) const fn new(kind: PickupKind, cell: IVec2, visible: bool) -> Self {
        Self {
            kind,
            cell,
            visible,
        }
    }
}

/// The kinds of the pickups.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PickupKind {
    /// One bomb more at a time.
    #[default]
    Bomb,
    /// One life more.
    Life,
}

/// The player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Player {
    /// Where the player is.
    pub(crate) collider: IRect,
    /// The direction the keys ask for.
    pub(crate) direction: IVec2,
    /// The velocity of the player.
    pub(crate) velocity: IVec2,
    /// The cell the player walks to.
    pub(crate) target_cell: IVec2,
    /// The speed of the player in meters per second.
    pub(crate) max_speed: i32,
    /// The lives of the player.
    pub(crate) lives: i32,
    /// How many bombs the player lights at a time.
    pub(crate) bomb_limit: i32,
}

impl Player {
    /// Creates the player.
    ///
    /// # Panics
    ///
    /// Panics when the max speed, the lives or the bomb limit are negative.
    #[must_use]
    pub(crate) fn new(
        collider: IRect,
        direction: IVec2,
        velocity: IVec2,
        target_cell: IVec2,
        max_speed: i32,
        lives: i32,
        bomb_limit: i32,
    ) -> Self {
        assert!(
            max_speed >= 0 && lives >= 0 && bomb_limit >= 0,
            "the max speed {max_speed}, lives {lives} and bomb limit {bomb_limit} of a player are not all 0 or more"
        );

        Self {
            collider,
            direction,
            velocity,
            target_cell,
            max_speed,
            lives,
            bomb_limit,
        }
    }
}

/// Creates the player standing on the center of a cell.
#[must_use]
pub(crate) fn create_player_in_cell(
    cell: IVec2,
    bombs_lit_at_a_time: i32,
    lives_at_the_start: i32,
    player_max_speed_meters_per_second: i32,
    player_size: i32,
) -> Player {
    let irect = calculate_collider_of_size_in_cell(cell, player_size, TILE_SIZE);

    Player::new(
        irect,
        IVec2::new(0, 0),
        IVec2::new(0, 0),
        cell,
        player_max_speed_meters_per_second,
        lives_at_the_start,
        bombs_lit_at_a_time,
    )
}

/// A destructible wall on a cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Wall {
    /// The cell of the wall.
    pub(crate) cell: IVec2,
    /// Whether the wall stands.
    pub(crate) standing: bool,
    /// Whether the wall stands in the next tick.
    pub(crate) standing_next: bool,
}

impl Wall {
    /// Creates a wall.
    #[must_use]
    pub(crate) const fn new(cell: IVec2, standing: bool) -> Self {
        Self {
            cell,
            standing,
            standing_next: standing,
        }
    }
}

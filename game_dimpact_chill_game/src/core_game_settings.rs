//! The settings a game of dimpact chill game starts with.

use fenrir_utils::math::{FIXED_POINT_ONE, METER};
use fenrir_utils::physics::TICKS_PER_SECOND;

use crate::core_entities::ENEMY_KIND_COUNT;

/// The settings of a game at its start.
pub(crate) const SETTINGS_AT_START: GameSettings = GameSettings {
    animation_ticks: 2 * TICKS_PER_SECOND / 3,
    blast_tiles: 2,
    bomb_fuse_ticks: 3 * TICKS_PER_SECOND,
    bomb_size: 12 * METER / 100,
    bombs_lit_at_a_time: 1,
    enemies_per_level: 1,
    enemy_hits_to_die: [1, 2, 1, 1],
    enemy_idle_ticks: 3 * TICKS_PER_SECOND / 2,
    enemy_max_speed_meters_per_second: METER / 3,
    enemy_size: 14 * METER / 100,
    enemy_state_ticks: 3 * TICKS_PER_SECOND,
    explosion_ticks: TICKS_PER_SECOND / 2,
    level_at_the_start: 1,
    lives_at_the_start: 3,
    necromancer_spawn_ticks: 20 * TICKS_PER_SECOND,
    particle_size_max: 12 * METER / 100,
    particle_ticks_max: TICKS_PER_SECOND * 3 / 2,
    particles_per_cell: 3,
    path_window_cells: 10,
    player_max_speed_meters_per_second: METER,
    player_size: 12 * METER / 100,
    seed: 20_260_925,
    shake_at_an_explosion: 3 * FIXED_POINT_ONE,
    shake_fade_per_tick: 6 * FIXED_POINT_ONE / TICKS_PER_SECOND,
};

/// The settings of a game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct GameSettings {
    /// The ticks of one beat of the animation of a sprite.
    pub(crate) animation_ticks: i32,
    /// How many tiles each arm of a blast reaches.
    pub(crate) blast_tiles: i32,
    /// The ticks from the drop of a bomb to its explosion.
    pub(crate) bomb_fuse_ticks: i32,
    /// The size of a bomb.
    pub(crate) bomb_size: i32,
    /// How many bombs the player lights at a time at the start.
    pub(crate) bombs_lit_at_a_time: i32,
    /// How many enemies the first level holds.
    pub(crate) enemies_per_level: i32,
    /// How many hits each enemy kind takes before it dies.
    pub(crate) enemy_hits_to_die: [i32; ENEMY_KIND_COUNT],
    /// The ticks an enemy stands still.
    pub(crate) enemy_idle_ticks: i32,
    /// The speed of the enemies in meters per second.
    pub(crate) enemy_max_speed_meters_per_second: i32,
    /// The size of an enemy.
    pub(crate) enemy_size: i32,
    /// The ticks an enemy walks.
    pub(crate) enemy_state_ticks: i32,
    /// The ticks an explosion shows.
    pub(crate) explosion_ticks: i32,
    /// The level a game starts at.
    pub(crate) level_at_the_start: i32,
    /// The lives of the player at the start.
    pub(crate) lives_at_the_start: i32,
    /// The ticks between two bats of a necromancer.
    pub(crate) necromancer_spawn_ticks: i32,
    /// The largest size of a particle.
    pub(crate) particle_size_max: i32,
    /// The most ticks a particle lives.
    pub(crate) particle_ticks_max: i32,
    /// How many particles a blast throws in each of its cells.
    pub(crate) particles_per_cell: i32,
    /// How many cells away an enemy picks the cell it walks to.
    pub(crate) path_window_cells: i32,
    /// The speed of the player in meters per second.
    pub(crate) player_max_speed_meters_per_second: i32,
    /// The size of the player.
    pub(crate) player_size: i32,
    /// The seed the world is generated from.
    pub(crate) seed: u64,
    /// The shake an explosion gives the screen, in fixed point.
    pub(crate) shake_at_an_explosion: i32,
    /// How much the shake fades per tick, in fixed point.
    pub(crate) shake_fade_per_tick: i32,
}

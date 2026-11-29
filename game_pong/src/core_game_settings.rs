//! The settings a game of pong starts with.

use fenrir_utils::math::{FIXED_POINT_ONE, METER};
use fenrir_utils::physics::TICKS_PER_SECOND;
use glam::IVec2;

/// The settings of a game at its start.
pub(crate) const SETTINGS_AT_START: GameSettings = GameSettings {
    ai_speed_at_the_start_meters_per_second: convert_meters_to_world_units(2.5),
    ai_speed_max_meters_per_second: 7 * METER,
    ai_speed_rise_per_level_meters_per_second: convert_meters_to_world_units(0.025),
    ball_direction_ratio: IVec2::new(12, 7),
    ball_size: convert_meters_to_world_units(0.32),
    ball_speed_meters_per_second: 5 * METER,
    bloom_fade_per_second: 5 * FIXED_POINT_ONE,
    field_height: convert_meters_to_world_units(10.8),
    field_width: convert_meters_to_world_units(19.2),
    level_at_start: 1,
    lowest_level: 1,
    paddle_height: 2 * METER,
    paddle_margin_x: convert_meters_to_world_units(0.6),
    paddle_ramp_ticks: TICKS_PER_SECOND / 5,
    paddle_speed_meters_per_second: 6 * METER,
    paddle_width: convert_meters_to_world_units(0.32),
    shake_fade_per_second: 15 * FIXED_POINT_ONE / 4,
    wall_thickness: METER,
    wins_per_level: 3,
};

/// The settings of a game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct GameSettings {
    /// The speed of the ai paddle at the first level.
    pub(crate) ai_speed_at_the_start_meters_per_second: i32,
    /// The most speed the ai paddle reaches.
    pub(crate) ai_speed_max_meters_per_second: i32,
    /// How much faster the ai paddle gets per level.
    pub(crate) ai_speed_rise_per_level_meters_per_second: i32,
    /// The ratio of the horizontal and the vertical speed of the ball.
    pub(crate) ball_direction_ratio: IVec2,
    /// The diameter of the ball.
    pub(crate) ball_size: i32,
    /// The speed of the ball.
    pub(crate) ball_speed_meters_per_second: i32,
    /// How fast the bloom of a paddle fades, in fixed point per second.
    pub(crate) bloom_fade_per_second: i32,
    /// The height of the field.
    pub(crate) field_height: i32,
    /// The width of the field.
    pub(crate) field_width: i32,
    /// The level a game starts at.
    pub(crate) level_at_start: i32,
    /// The lowest level before the game is lost.
    pub(crate) lowest_level: i32,
    /// The height of a paddle.
    pub(crate) paddle_height: i32,
    /// The distance of a paddle from the side of the field.
    pub(crate) paddle_margin_x: i32,
    /// The ticks a paddle takes to ramp up to its full speed.
    pub(crate) paddle_ramp_ticks: i32,
    /// The full speed of the paddle of the player.
    pub(crate) paddle_speed_meters_per_second: i32,
    /// The width of a paddle.
    pub(crate) paddle_width: i32,
    /// How fast the shake fades, in fixed point per second.
    pub(crate) shake_fade_per_second: i32,
    /// The thickness of the walls around the field.
    pub(crate) wall_thickness: i32,
    /// The wins the player needs for the next level.
    pub(crate) wins_per_level: i32,
}

/// Returns the world units of a length in meters, rounded to the nearest unit.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "the lengths of the game are far below the size where i32 overflows"
)]
pub(crate) const fn convert_meters_to_world_units(meters: f64) -> i32 {
    let units = meters * METER as f64;
    if units < 0.0 {
        return (units - 0.5) as i32;
    }

    (units + 0.5) as i32
}

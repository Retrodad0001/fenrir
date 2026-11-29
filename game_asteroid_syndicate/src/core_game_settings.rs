//! The settings a game of asteroid syndicate starts with.

use fenrir_utils::math::METER;

/// The settings of a game at its start.
pub(crate) const SETTINGS_AT_START: GameSettings = GameSettings {
    asteroid_small_height: convert_meters_to_world_units(0.32),
    asteroid_small_width: convert_meters_to_world_units(0.32),
    field_height: convert_meters_to_world_units(10.8),
    field_width: convert_meters_to_world_units(19.2),
};

/// The settings of a game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct GameSettings {
    /// The height of a small asteroid.
    pub(crate) asteroid_small_height: i32,
    /// The width of a small asteroid.
    pub(crate) asteroid_small_width: i32,
    /// The height of the field.
    pub(crate) field_height: i32,
    /// The width of the field.
    pub(crate) field_width: i32,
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

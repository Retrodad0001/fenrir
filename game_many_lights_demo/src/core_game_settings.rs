//! The settings the demo starts with.

use fenrir_utils::math::METER;

/// The settings of the demo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct GameSettings {
    /// The thickness of the walls at the edges of the cave.
    pub(crate) edge_thickness: i32,
    /// The width and the height of a light.
    pub(crate) light_size: i32,
    /// The fastest speed a light starts with on an axis.
    pub(crate) light_speed_fastest_meters_per_second: i32,
    /// The slowest speed a light starts with on an axis.
    pub(crate) light_speed_slowest_meters_per_second: i32,
    /// How often a wall or a light tries a random place before it gives up.
    pub(crate) placement_tries: usize,
    /// The seed of the random places and speeds of a new world.
    pub(crate) seed: u64,
    /// The length of an inner wall.
    pub(crate) wall_length: i32,
    /// How far an inner wall moves up and down from where it starts.
    pub(crate) wall_reach_meters: i32,
    /// The speed of the inner walls.
    pub(crate) wall_speed_meters_per_second: i32,
    /// The thickness of an inner wall.
    pub(crate) wall_thickness: i32,
}

/// Returns the world units of a length in meters, rounded to the nearest unit.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "the lengths of the demo are far below the size where i32 overflows"
)]
pub(crate) const fn convert_meters_to_world_units(meters: f64) -> i32 {
    let units = meters * METER as f64;
    if units < 0.0 {
        return (units - 0.5) as i32;
    }

    (units + 0.5) as i32
}

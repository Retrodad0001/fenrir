//! Fixed point units and conversions between the screen, the world and the grid.

use glam::{IVec2, Mat4, Vec2, Vec3};

use crate::physics::TICKS_PER_SECOND;
use crate::types::{Camera2D, FRect, IRect};

/// One whole unit in fixed point.
pub const FIXED_POINT_ONE: i32 = 1024;
/// One meter in world units.
pub const METER: i32 = 100 * FIXED_POINT_ONE;
/// The position that stands for no pointer on the screen.
pub const NO_POINTER: IVec2 = IVec2::new(-1, -1);

/// Returns the grid cell under the center of a collider.
#[must_use]
pub fn calculate_cell_under_collider(collider: IRect, tile_size: i32) -> IVec2 {
    calculate_center_collider(collider) / tile_size
}

/// Returns the center of a collider.
#[must_use]
pub const fn calculate_center_collider(collider: IRect) -> IVec2 {
    IVec2::new(collider.x + collider.w / 2, collider.y + collider.h / 2)
}

/// Returns the center of a float rectangle.
#[must_use]
#[expect(
    clippy::suboptimal_flops,
    reason = "the multiply and the add round apart, as in the Odin code"
)]
pub const fn calculate_center_frect(frect: FRect) -> Vec2 {
    Vec2::new(frect.x + frect.w * 0.5, frect.y + frect.h * 0.5)
}

/// Returns how far a speed in meters per second moves in one tick.
#[must_use]
pub const fn calculate_distance_per_tick(speed_meter_per_sec: i32) -> i32 {
    speed_meter_per_sec / TICKS_PER_SECOND
}

/// Returns the part of the world the screen shows, or `None` for a camera without zoom.
#[must_use]
pub fn calculate_screen_rect_in_world(camera: Camera2D, screen_size: IVec2) -> Option<IRect> {
    let top_left = get_screen_to_world_2d(IVec2::new(0, 0), camera)?;
    let bottom_right = get_screen_to_world_2d(screen_size, camera)?;

    Some(IRect::new(
        top_left.x,
        top_left.y,
        bottom_right.x - top_left.x,
        bottom_right.y - top_left.y,
    ))
}

/// Converts an integer rectangle to a float rectangle in the given unit.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "world coordinates stay far below the range where f32 loses whole units"
)]
pub fn convert_irect_to_frect(irect: IRect, unit: i32) -> FRect {
    let unit = unit as f32;
    FRect::new(
        irect.x as f32 / unit,
        irect.y as f32 / unit,
        irect.w as f32 / unit,
        irect.h as f32 / unit,
    )
}

/// Returns the matrix that moves the camera corner to the origin and scales by the zoom.
#[must_use]
pub fn get_camera_matrix_2d(camera: Camera2D) -> Mat4 {
    let corner = camera.corner.as_vec2();
    Mat4::from_scale(Vec3::new(camera.zoom_factor, camera.zoom_factor, 1.0))
        * Mat4::from_translation(Vec3::new(-corner.x, -corner.y, 0.0))
}

/// Converts a screen position to a world position, or `None` for a camera without zoom.
#[must_use]
pub fn get_screen_to_world_2d(position: IVec2, camera: Camera2D) -> Option<IVec2> {
    if camera.zoom_factor <= 0.0 {
        return None;
    }

    let position_in_the_world = position.as_vec2() / camera.zoom_factor + camera.corner.as_vec2();
    Some(position_in_the_world.floor().as_ivec2())
}

/// Converts a world position to a screen position.
#[must_use]
pub fn get_world_to_screen_2d(position: IVec2, camera: Camera2D) -> IVec2 {
    let position_on_the_screen = (position - camera.corner).as_vec2() * camera.zoom_factor;
    position_on_the_screen.floor().as_ivec2()
}

#[cfg(test)]
#[path = "math_tests.rs"]
mod tests;

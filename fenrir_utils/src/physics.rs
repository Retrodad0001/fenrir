//! Timing constants and collision checks.

use crate::types::{FRect, ICircle, IRect};
use glam::IVec2;

/// The frames the games draw per second.
pub const FRAMES_PER_SECOND: i32 = 60;
/// The milliseconds in one second.
pub const MILLISECONDS_PER_SECOND: f64 = 1000.0;
/// The nanoseconds in one second.
pub const NANOSECONDS_PER_SECOND: i64 = 1_000_000_000;
/// The game logic ticks per second.
pub const TICKS_PER_SECOND: i32 = 30;

/// Returns whether a circle overlaps a rectangle.
#[must_use]
pub const fn check_collision_circle_rec(circle: ICircle, rec: IRect) -> bool {
    let horizontal_away_doubled =
        (2 * circle.center.x as i64 - (2 * rec.x as i64 + rec.w as i64)).abs();
    let vertical_away_doubled =
        (2 * circle.center.y as i64 - (2 * rec.y as i64 + rec.h as i64)).abs();
    let radius_doubled = 2 * circle.radius as i64;
    let circle_is_too_far_horizontally = horizontal_away_doubled > rec.w as i64 + radius_doubled;
    let circle_is_too_far_vertically = vertical_away_doubled > rec.h as i64 + radius_doubled;
    if circle_is_too_far_horizontally || circle_is_too_far_vertically {
        return false;
    }

    let center_is_inside_rect_horizontally = horizontal_away_doubled <= rec.w as i64;
    let center_is_inside_rect_vertically = vertical_away_doubled <= rec.h as i64;
    if center_is_inside_rect_horizontally || center_is_inside_rect_vertically {
        return true;
    }

    let horizontal_corner_doubled = horizontal_away_doubled - rec.w as i64;
    let vertical_corner_doubled = vertical_away_doubled - rec.h as i64;

    horizontal_corner_doubled * horizontal_corner_doubled
        + vertical_corner_doubled * vertical_corner_doubled
        <= radius_doubled * radius_doubled
}

/// Returns whether two float rectangles overlap.
#[must_use]
pub fn check_collision_frecs(frec_1: FRect, frec_2: FRect) -> bool {
    let frec_1_starts_before_frec_2_ends_on_x = frec_1.x < frec_2.x + frec_2.w;
    let frec_1_ends_after_frec_2_starts_on_x = frec_1.x + frec_1.w > frec_2.x;
    let frec_1_starts_before_frec_2_ends_on_y = frec_1.y < frec_2.y + frec_2.h;
    let frec_1_ends_after_frec_2_starts_on_y = frec_1.y + frec_1.h > frec_2.y;

    frec_1_starts_before_frec_2_ends_on_x
        && frec_1_ends_after_frec_2_starts_on_x
        && frec_1_starts_before_frec_2_ends_on_y
        && frec_1_ends_after_frec_2_starts_on_y
}

/// Returns whether a point lies inside a rectangle.
#[must_use]
pub const fn check_collision_point_rec(point: IVec2, rec: IRect) -> bool {
    let point_is_on_or_after_left_edge = point.x >= rec.x;
    let point_is_before_right_edge = point.x < rec.x + rec.w;
    let point_is_on_or_below_top_edge = point.y >= rec.y;
    let point_is_above_bottom_edge = point.y < rec.y + rec.h;

    point_is_on_or_after_left_edge
        && point_is_before_right_edge
        && point_is_on_or_below_top_edge
        && point_is_above_bottom_edge
}

/// Returns whether two rectangles overlap.
#[must_use]
pub const fn check_collision_recs(rec_1: IRect, rec_2: IRect) -> bool {
    let rec_1_starts_before_rec_2_ends_on_x = rec_1.x < rec_2.x + rec_2.w;
    let rec_1_ends_after_rec_2_starts_on_x = rec_1.x + rec_1.w > rec_2.x;
    let rec_1_starts_before_rec_2_ends_on_y = rec_1.y < rec_2.y + rec_2.h;
    let rec_1_ends_after_rec_2_starts_on_y = rec_1.y + rec_1.h > rec_2.y;

    rec_1_starts_before_rec_2_ends_on_x
        && rec_1_ends_after_rec_2_starts_on_x
        && rec_1_starts_before_rec_2_ends_on_y
        && rec_1_ends_after_rec_2_starts_on_y
}

/// Returns the overlap of two rectangles, or an empty rectangle when they do not overlap.
#[must_use]
pub fn get_collision_rec(rec_1: IRect, rec_2: IRect) -> IRect {
    let left = rec_1.x.max(rec_2.x);
    let right = (rec_1.x + rec_1.w).min(rec_2.x + rec_2.w);
    let top = rec_1.y.max(rec_2.y);
    let bottom = (rec_1.y + rec_1.h).min(rec_2.y + rec_2.h);
    if left >= right || top >= bottom {
        return IRect::new(0, 0, 0, 0);
    }

    IRect::new(left, top, right - left, bottom - top)
}

#[cfg(test)]
#[path = "physics_tests.rs"]
mod tests;

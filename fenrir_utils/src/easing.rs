//! Easing curves on fixed point progress.

use crate::math::FIXED_POINT_ONE;

/// Eases a progress between 0 and [`FIXED_POINT_ONE`] in and out with a quadratic curve.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "the eased progress lies between 0 and FIXED_POINT_ONE, which fits an i32"
)]
pub const fn calculate_ease_in_out_quad_progress(progress: i32) -> i32 {
    const FRACTION_ONE: i64 = 1 << 30;
    let fraction = progress as i64 * FRACTION_ONE / FIXED_POINT_ONE as i64;
    let eased = if fraction < FRACTION_ONE / 2 {
        2 * (fraction * fraction / FRACTION_ONE)
    } else {
        let remaining = 2 * FRACTION_ONE - 2 * fraction;
        FRACTION_ONE - remaining * remaining / FRACTION_ONE / 2
    };

    ((eased * FIXED_POINT_ONE as i64 + FRACTION_ONE / 2) / FRACTION_ONE) as i32
}

#[cfg(test)]
#[path = "easing_tests.rs"]
mod tests;

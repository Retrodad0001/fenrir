use super::calculate_ease_in_out_quad_progress;
use crate::math::FIXED_POINT_ONE;

#[test]
fn assert_that_ease_in_out_quad_half_progress_is_half() {
    const CURRENT_PROGRESS: i32 = FIXED_POINT_ONE / 2;
    let eased = calculate_ease_in_out_quad_progress(CURRENT_PROGRESS);

    const EXPECTED_EASED: i32 = 512;
    assert_eq!(
        eased, EXPECTED_EASED,
        "the eased progress halfway the curve should be {EXPECTED_EASED}, it is {eased}"
    );
}

#[test]
fn assert_that_ease_in_out_quad_of_full_progress_is_fixed_point_one() {
    const CURRENT_PROGRESS: i32 = FIXED_POINT_ONE;
    let eased = calculate_ease_in_out_quad_progress(CURRENT_PROGRESS);

    const EXPECTED_EASED: i32 = 1024;
    assert_eq!(
        eased, EXPECTED_EASED,
        "the eased progress at the end of the curve should be {EXPECTED_EASED}, it is {eased}"
    );
}

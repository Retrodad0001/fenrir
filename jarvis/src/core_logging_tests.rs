use super::{SCREEN_LINE_MAX, calculate_index_of_screen_line};

#[test]
fn assert_that_index_of_screen_line_wraps_after_last_line() {
    const CURRENT_PLACE_FROM_THE_OLDEST: usize = 2;
    const CURRENT_SCREEN_LINE_FIRST: usize = SCREEN_LINE_MAX - 1;
    let index =
        calculate_index_of_screen_line(CURRENT_PLACE_FROM_THE_OLDEST, CURRENT_SCREEN_LINE_FIRST);

    const EXPECTED_INDEX: usize = 1;
    assert_eq!(
        index, EXPECTED_INDEX,
        "the index of the screen line after the wrap should be {EXPECTED_INDEX}, it is {index}"
    );
}

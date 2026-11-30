use super::{SCREEN_LINE_MAX, calculate_index_of_screen_line};

#[test]
fn given_first_screen_line_at_last_index_when_index_two_lines_later_is_calculated_then_it_wraps_to_index_1()
 {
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

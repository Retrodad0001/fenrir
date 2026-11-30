use super::{DefaultRandomState, get_random_i32_between};

#[test]
fn given_smallest_and_largest_when_random_number_is_drawn_then_it_lies_between_them() {
    const CURRENT_SEED: u64 = 7;
    let mut generator = DefaultRandomState::new(CURRENT_SEED);

    const CURRENT_LARGEST: i32 = 6;
    const CURRENT_SMALLEST: i32 = 1;
    let random_number = get_random_i32_between(CURRENT_SMALLEST, CURRENT_LARGEST, &mut generator);

    const EXPECTED_LARGEST: i32 = CURRENT_LARGEST;
    const EXPECTED_SMALLEST: i32 = CURRENT_SMALLEST;
    assert!(
        (EXPECTED_SMALLEST..=EXPECTED_LARGEST).contains(&random_number),
        "the random number should lie between {EXPECTED_SMALLEST} and {EXPECTED_LARGEST}, it is {random_number}"
    );
}

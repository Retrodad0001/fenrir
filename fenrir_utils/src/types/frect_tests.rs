use super::FRect;

#[test]
fn assert_that_created_frect_holds_place_and_size_it_was_given() {
    const CURRENT_X: f32 = 1.5;
    const CURRENT_Y: f32 = -2.5;
    const CURRENT_W: f32 = 3.25;
    const CURRENT_H: f32 = 4.75;
    let result = FRect::new(CURRENT_X, CURRENT_Y, CURRENT_W, CURRENT_H);

    const EXPECTED: FRect = FRect {
        x: 1.5,
        y: -2.5,
        w: 3.25,
        h: 4.75,
    };
    assert_eq!(
        result, EXPECTED,
        "the created frect should be {EXPECTED:?}, it is {result:?}"
    );
}

#[test]
#[should_panic(expected = "the size of a rect is -2 by 3, which is negative")]
fn assert_that_frect_with_negative_width_stops_on_assert() {
    const CURRENT_W: f32 = -2.0;
    let _frect = FRect::new(0.0, 0.0, CURRENT_W, 3.0);
}

use super::IRect;

#[test]
fn assert_that_created_irect_holds_place_and_size_it_was_given() {
    const CURRENT_X: i32 = 1;
    const CURRENT_Y: i32 = -2;
    const CURRENT_W: i32 = 3;
    const CURRENT_H: i32 = 4;
    let result = IRect::new(CURRENT_X, CURRENT_Y, CURRENT_W, CURRENT_H);

    const EXPECTED: IRect = IRect {
        x: 1,
        y: -2,
        w: 3,
        h: 4,
    };
    assert_eq!(
        result, EXPECTED,
        "the created irect should be {EXPECTED:?}, it is {result:?}"
    );
}

#[test]
#[should_panic(expected = "the size of a rect is 5 by -4, which is negative")]
fn assert_that_irect_with_negative_height_stops_on_assert() {
    const CURRENT_H: i32 = -4;
    let _irect = IRect::new(0, 0, 5, CURRENT_H);
}

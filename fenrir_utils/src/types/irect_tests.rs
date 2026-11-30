use super::IRect;

#[test]
fn given_place_and_size_when_irect_is_created_then_it_holds_them() {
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
fn given_negative_height_when_irect_is_created_then_it_stops_on_assert() {
    const CURRENT_H: i32 = -4;
    let _irect = IRect::new(0, 0, 5, CURRENT_H);
}

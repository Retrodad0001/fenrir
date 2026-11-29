use super::FColor;

#[test]
fn assert_that_created_fcolor_holds_channels_it_was_given() {
    const CURRENT_R: f32 = 0.1;
    const CURRENT_G: f32 = 0.2;
    const CURRENT_B: f32 = 0.3;
    const CURRENT_A: f32 = 0.4;
    let result = FColor::new(CURRENT_R, CURRENT_G, CURRENT_B, CURRENT_A);

    const EXPECTED: FColor = FColor {
        r: 0.1,
        g: 0.2,
        b: 0.3,
        a: 0.4,
    };
    assert_eq!(
        result, EXPECTED,
        "the created fcolor should be {EXPECTED:?}, it is {result:?}"
    );
}

#[test]
#[should_panic(
    expected = "the channels of a color are 1.5, 0, 0 and 1, which are not all between 0 and 1"
)]
fn assert_that_fcolor_with_channel_above_one_stops_on_assert() {
    const CURRENT_R: f32 = 1.5;
    let _fcolor = FColor::new(CURRENT_R, 0.0, 0.0, 1.0);
}

#[test]
#[should_panic(
    expected = "the channels of a color are 0, 0, 0 and -0.5, which are not all between 0 and 1"
)]
fn assert_that_fcolor_with_negative_channel_stops_on_assert() {
    const CURRENT_A: f32 = -0.5;
    let _fcolor = FColor::new(0.0, 0.0, 0.0, CURRENT_A);
}

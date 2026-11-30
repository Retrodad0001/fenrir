use super::FColor;

#[test]
fn given_channels_when_fcolor_is_created_then_it_holds_them() {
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
fn given_channel_above_one_when_fcolor_is_created_then_it_stops_on_assert() {
    const CURRENT_R: f32 = 1.5;
    let _fcolor = FColor::new(CURRENT_R, 0.0, 0.0, 1.0);
}

#[test]
#[should_panic(
    expected = "the channels of a color are 0, 0, 0 and -0.5, which are not all between 0 and 1"
)]
fn given_negative_channel_when_fcolor_is_created_then_it_stops_on_assert() {
    const CURRENT_A: f32 = -0.5;
    let _fcolor = FColor::new(0.0, 0.0, 0.0, CURRENT_A);
}

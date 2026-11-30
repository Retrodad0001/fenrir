use glam::IVec2;

use super::ICircle;

#[test]
fn given_center_and_radius_when_icircle_is_created_then_it_holds_them() {
    const CURRENT_CENTER: IVec2 = IVec2::new(10, -20);
    const CURRENT_RADIUS: i32 = 5;
    let result = ICircle::new(CURRENT_CENTER, CURRENT_RADIUS);

    const EXPECTED: ICircle = ICircle {
        center: IVec2::new(10, -20),
        radius: 5,
    };
    assert_eq!(
        result, EXPECTED,
        "the created icircle should be {EXPECTED:?}, it is {result:?}"
    );
}

#[test]
#[should_panic(expected = "the radius of a circle is -1, which is negative")]
fn given_negative_radius_when_icircle_is_created_then_it_stops_on_assert() {
    const CURRENT_RADIUS: i32 = -1;
    let _icircle = ICircle::new(IVec2::new(0, 0), CURRENT_RADIUS);
}

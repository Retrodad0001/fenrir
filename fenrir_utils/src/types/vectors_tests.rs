use glam::{IVec2, Vec2};

#[test]
fn given_components_when_fvec2_is_created_then_it_holds_them() {
    const CURRENT_X: f32 = 1.5;
    const CURRENT_Y: f32 = -2.5;
    let result = Vec2::new(CURRENT_X, CURRENT_Y);

    const EXPECTED: Vec2 = Vec2::new(1.5, -2.5);
    assert_eq!(
        result, EXPECTED,
        "the created fvec2 should be {EXPECTED:?}, it is {result:?}"
    );
}

#[test]
fn given_column_and_row_when_icell_is_created_then_it_holds_them() {
    const CURRENT_X: i32 = 3;
    const CURRENT_Y: i32 = 7;
    let result = IVec2::new(CURRENT_X, CURRENT_Y);

    const EXPECTED: IVec2 = IVec2::new(3, 7);
    assert_eq!(
        result, EXPECTED,
        "the created icell should be {EXPECTED:?}, it is {result:?}"
    );
}

#[test]
fn given_components_when_ivec2_is_created_then_it_holds_them() {
    const CURRENT_X: i32 = 1;
    const CURRENT_Y: i32 = -2;
    let result = IVec2::new(CURRENT_X, CURRENT_Y);

    const EXPECTED: IVec2 = IVec2::new(1, -2);
    assert_eq!(
        result, EXPECTED,
        "the created ivec2 should be {EXPECTED:?}, it is {result:?}"
    );
}

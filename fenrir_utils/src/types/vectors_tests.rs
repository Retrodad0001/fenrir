use glam::{IVec2, Vec2};

#[test]
fn assert_that_created_fvec2_holds_components_it_was_given() {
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
fn assert_that_created_icell_holds_column_and_row_it_was_given() {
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
fn assert_that_created_ivec2_holds_components_it_was_given() {
    const CURRENT_X: i32 = 1;
    const CURRENT_Y: i32 = -2;
    let result = IVec2::new(CURRENT_X, CURRENT_Y);

    const EXPECTED: IVec2 = IVec2::new(1, -2);
    assert_eq!(
        result, EXPECTED,
        "the created ivec2 should be {EXPECTED:?}, it is {result:?}"
    );
}

use glam::IVec2;

use super::{
    check_collision_circle_rec, check_collision_frecs, check_collision_point_rec,
    check_collision_recs, get_collision_rec,
};
use crate::math::METER;
use crate::types::{FRect, ICircle, IRect};

#[test]
fn given_point_inside_rect_when_collision_is_checked_then_they_collide() {
    const CURRENT_POINT: IVec2 = IVec2::new(METER, METER);
    const CURRENT_RECT: IRect = IRect {
        x: 0,
        y: 0,
        w: 2 * METER,
        h: 2 * METER,
    };
    let collides = check_collision_point_rec(CURRENT_POINT, CURRENT_RECT);

    const EXPECTED_COLLIDES: bool = true;
    assert_eq!(
        collides, EXPECTED_COLLIDES,
        "that the point inside the rect collides with it should be {EXPECTED_COLLIDES}, it is {collides}"
    );
}

#[test]
fn given_circle_beyond_corner_of_rect_when_collision_is_checked_then_they_do_not_collide() {
    const CURRENT_CIRCLE: ICircle = ICircle {
        center: IVec2::new(6 * METER, 4 * METER),
        radius: METER,
    };
    const CURRENT_RECT: IRect = IRect {
        x: 0,
        y: 0,
        w: 4 * METER,
        h: 2 * METER,
    };
    let collides = check_collision_circle_rec(CURRENT_CIRCLE, CURRENT_RECT);

    const EXPECTED_COLLIDES: bool = false;
    assert_eq!(
        collides, EXPECTED_COLLIDES,
        "that the circle beyond the corner of the rect collides with it should be {EXPECTED_COLLIDES}, it is {collides}"
    );
}

#[test]
fn given_circle_reaching_into_rect_when_collision_is_checked_then_they_collide() {
    const CURRENT_CIRCLE: ICircle = ICircle {
        center: IVec2::new(5 * METER, METER),
        radius: 2 * METER,
    };
    const CURRENT_RECT: IRect = IRect {
        x: 0,
        y: 0,
        w: 4 * METER,
        h: 2 * METER,
    };
    let collides = check_collision_circle_rec(CURRENT_CIRCLE, CURRENT_RECT);

    const EXPECTED_COLLIDES: bool = true;
    assert_eq!(
        collides, EXPECTED_COLLIDES,
        "that the circle collides with the rect it reaches into should be {EXPECTED_COLLIDES}, it is {collides}"
    );
}

#[test]
fn given_circle_whose_edge_touches_corner_of_rect_when_collision_is_checked_then_they_collide() {
    const CURRENT_CIRCLE: ICircle = ICircle {
        center: IVec2::new(7 * METER, 6 * METER),
        radius: 5 * METER,
    };
    const CURRENT_RECT: IRect = IRect {
        x: 0,
        y: 0,
        w: 4 * METER,
        h: 2 * METER,
    };
    let collides = check_collision_circle_rec(CURRENT_CIRCLE, CURRENT_RECT);

    const EXPECTED_COLLIDES: bool = true;
    assert_eq!(
        collides, EXPECTED_COLLIDES,
        "that the circle whose edge just reaches the corner of the rect collides with it should be {EXPECTED_COLLIDES}, it is {collides}"
    );
}

#[test]
fn given_two_rects_apart_when_collision_rect_is_calculated_then_it_is_empty() {
    const CURRENT_RECT_1: IRect = IRect {
        x: 0,
        y: 0,
        w: METER,
        h: METER,
    };
    const CURRENT_RECT_2: IRect = IRect {
        x: 2 * METER,
        y: 2 * METER,
        w: METER,
        h: METER,
    };
    let collision_rect = get_collision_rec(CURRENT_RECT_1, CURRENT_RECT_2);

    const EXPECTED_COLLISION_RECT: IRect = IRect {
        x: 0,
        y: 0,
        w: 0,
        h: 0,
    };
    assert_eq!(
        collision_rect, EXPECTED_COLLISION_RECT,
        "the overlap of the two rects that lie apart should be {EXPECTED_COLLISION_RECT:?}, it is {collision_rect:?}"
    );
}

#[test]
fn given_two_overlapping_rects_when_collision_rect_is_calculated_then_it_is_their_overlap() {
    const CURRENT_RECT_1: IRect = IRect {
        x: 0,
        y: 0,
        w: 2 * METER,
        h: 2 * METER,
    };
    const CURRENT_RECT_2: IRect = IRect {
        x: METER,
        y: METER,
        w: 2 * METER,
        h: 2 * METER,
    };
    let collision_rect = get_collision_rec(CURRENT_RECT_1, CURRENT_RECT_2);

    const EXPECTED_COLLISION_RECT: IRect = IRect {
        x: METER,
        y: METER,
        w: METER,
        h: METER,
    };
    assert_eq!(
        collision_rect, EXPECTED_COLLISION_RECT,
        "the overlap of the two rects should be {EXPECTED_COLLISION_RECT:?}, it is {collision_rect:?}"
    );
}

#[test]
fn given_draw_rect_beside_screen_rect_when_collision_is_checked_then_they_do_not_collide() {
    const CURRENT_DRAW_RECT: FRect = FRect {
        x: 150.0,
        y: 10.0,
        w: 10.0,
        h: 10.0,
    };
    const CURRENT_SCREEN_RECT: FRect = FRect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 60.0,
    };
    let collides = check_collision_frecs(CURRENT_DRAW_RECT, CURRENT_SCREEN_RECT);

    const EXPECTED_COLLIDES: bool = false;
    assert_eq!(
        collides, EXPECTED_COLLIDES,
        "that a draw rect right of the screen rect collides with it should be {EXPECTED_COLLIDES}, it is {collides}"
    );
}

#[test]
fn given_draw_rect_inside_screen_rect_when_collision_is_checked_then_they_collide() {
    const CURRENT_DRAW_RECT: FRect = FRect {
        x: 10.0,
        y: 10.0,
        w: 5.0,
        h: 5.0,
    };
    const CURRENT_SCREEN_RECT: FRect = FRect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 60.0,
    };
    let collides = check_collision_frecs(CURRENT_DRAW_RECT, CURRENT_SCREEN_RECT);

    const EXPECTED_COLLIDES: bool = true;
    assert_eq!(
        collides, EXPECTED_COLLIDES,
        "that a draw rect inside the screen rect collides with it should be {EXPECTED_COLLIDES}, it is {collides}"
    );
}

#[test]
fn given_draw_rect_touching_edge_of_screen_rect_when_collision_is_checked_then_they_do_not_collide()
{
    const CURRENT_DRAW_RECT: FRect = FRect {
        x: 100.0,
        y: 10.0,
        w: 10.0,
        h: 10.0,
    };
    const CURRENT_SCREEN_RECT: FRect = FRect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 60.0,
    };
    let collides = check_collision_frecs(CURRENT_DRAW_RECT, CURRENT_SCREEN_RECT);

    const EXPECTED_COLLIDES: bool = false;
    assert_eq!(
        collides, EXPECTED_COLLIDES,
        "that a draw rect that only touches the right edge of the screen rect collides with it should be {EXPECTED_COLLIDES}, it is {collides}"
    );
}

#[test]
fn given_point_on_right_edge_of_rect_when_collision_is_checked_then_they_do_not_collide() {
    const CURRENT_POINT: IVec2 = IVec2::new(2 * METER, METER);
    const CURRENT_RECT: IRect = IRect {
        x: 0,
        y: 0,
        w: 2 * METER,
        h: 2 * METER,
    };
    let collides = check_collision_point_rec(CURRENT_POINT, CURRENT_RECT);

    const EXPECTED_COLLIDES: bool = false;
    assert_eq!(
        collides, EXPECTED_COLLIDES,
        "that the point on the right edge of the rect collides with it should be {EXPECTED_COLLIDES}, it is {collides}"
    );
}

#[test]
fn given_point_on_top_left_corner_of_rect_when_collision_is_checked_then_they_collide() {
    const CURRENT_POINT: IVec2 = IVec2::new(METER, METER);
    const CURRENT_RECT: IRect = IRect {
        x: METER,
        y: METER,
        w: 2 * METER,
        h: 2 * METER,
    };
    let collides = check_collision_point_rec(CURRENT_POINT, CURRENT_RECT);

    const EXPECTED_COLLIDES: bool = true;
    assert_eq!(
        collides, EXPECTED_COLLIDES,
        "that the point on the top left corner of the rect collides with it should be {EXPECTED_COLLIDES}, it is {collides}"
    );
}

#[test]
fn given_two_overlapping_rects_when_collision_is_checked_then_they_collide() {
    const CURRENT_RECT_1: IRect = IRect {
        x: 0,
        y: 0,
        w: 2 * METER,
        h: 2 * METER,
    };
    const CURRENT_RECT_2: IRect = IRect {
        x: METER,
        y: METER,
        w: 2 * METER,
        h: 2 * METER,
    };
    let collides = check_collision_recs(CURRENT_RECT_1, CURRENT_RECT_2);

    const EXPECTED_COLLIDES: bool = true;
    assert_eq!(
        collides, EXPECTED_COLLIDES,
        "that the two overlapping rects collide should be {EXPECTED_COLLIDES}, it is {collides}"
    );
}

#[test]
fn given_two_rects_that_only_touch_when_collision_is_checked_then_they_do_not_collide() {
    const CURRENT_RECT_1: IRect = IRect {
        x: 0,
        y: 0,
        w: 2 * METER,
        h: 2 * METER,
    };
    const CURRENT_RECT_2: IRect = IRect {
        x: 2 * METER,
        y: 0,
        w: 2 * METER,
        h: 2 * METER,
    };
    let collides = check_collision_recs(CURRENT_RECT_1, CURRENT_RECT_2);

    const EXPECTED_COLLIDES: bool = false;
    assert_eq!(
        collides, EXPECTED_COLLIDES,
        "that the two rects that only touch collide should be {EXPECTED_COLLIDES}, it is {collides}"
    );
}

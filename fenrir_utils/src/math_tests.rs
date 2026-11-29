use glam::{IVec2, Mat4, Vec2};

use super::{
    METER, calculate_cell_under_collider, calculate_center_collider, calculate_center_frect,
    calculate_distance_per_tick, calculate_screen_rect_in_world, convert_irect_to_frect,
    get_camera_matrix_2d, get_screen_to_world_2d, get_world_to_screen_2d,
};
use crate::types::{Camera2D, FRect, IRect};

#[test]
fn assert_that_an_irect_converts_to_an_frect_in_unit_it_was_given() {
    const CURRENT_IRECT: IRect = IRect {
        x: METER,
        y: 2 * METER,
        w: 3 * METER,
        h: 4 * METER,
    };
    let frect = convert_irect_to_frect(CURRENT_IRECT, METER);

    const EXPECTED_FRECT: FRect = FRect {
        x: 1.0,
        y: 2.0,
        w: 3.0,
        h: 4.0,
    };
    assert_eq!(
        frect, EXPECTED_FRECT,
        "the frect in meters of the irect should be {EXPECTED_FRECT:?}, it is {frect:?}"
    );
}

#[test]
fn assert_that_camera_matrix_moves_corner_to_origin_and_scales_by_zoom() {
    const CURRENT_CAMERA: Camera2D = Camera2D {
        corner: IVec2::new(10, 20),
        zoom_factor: 2.0,
    };
    let camera_matrix = get_camera_matrix_2d(CURRENT_CAMERA);

    let expected_camera_matrix = Mat4::from_cols_array(&[
        2.0, 0.0, 0.0, -20.0, 0.0, 2.0, 0.0, -40.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ])
    .transpose();
    assert_eq!(
        camera_matrix, expected_camera_matrix,
        "the matrix of the camera should be {expected_camera_matrix:?}, it is {camera_matrix:?}"
    );
}

#[test]
fn assert_that_camera_without_zoom_gives_no_screen_rect() {
    const CURRENT_CAMERA: Camera2D = Camera2D {
        corner: IVec2::new(10, 20),
        zoom_factor: 0.0,
    };
    const CURRENT_SCREEN_SIZE: IVec2 = IVec2::new(100, 60);
    let calculated = calculate_screen_rect_in_world(CURRENT_CAMERA, CURRENT_SCREEN_SIZE).is_some();

    const EXPECTED_CALCULATED: bool = false;
    assert_eq!(
        calculated, EXPECTED_CALCULATED,
        "that a camera without zoom gives a screen rect should be {EXPECTED_CALCULATED}, it is {calculated}"
    );
}

#[test]
fn assert_that_cell_under_a_collider_is_cell_under_its_center() {
    const CURRENT_TILE_SIZE: i32 = METER;
    const CURRENT_COLLIDER: IRect = IRect {
        x: 2 * CURRENT_TILE_SIZE,
        y: 3 * CURRENT_TILE_SIZE,
        w: CURRENT_TILE_SIZE,
        h: CURRENT_TILE_SIZE,
    };
    let cell = calculate_cell_under_collider(CURRENT_COLLIDER, CURRENT_TILE_SIZE);

    const EXPECTED_CELL: IVec2 = IVec2::new(2, 3);
    assert_eq!(
        cell, EXPECTED_CELL,
        "the cell under the collider should be {EXPECTED_CELL:?}, it is {cell:?}"
    );
}

#[test]
fn assert_that_cell_under_collider_inside_first_tile_is_first_cell() {
    const CURRENT_TILE_SIZE: i32 = METER;
    const CURRENT_COLLIDER: IRect = IRect {
        x: 0,
        y: 0,
        w: CURRENT_TILE_SIZE / 2,
        h: CURRENT_TILE_SIZE / 2,
    };
    let cell = calculate_cell_under_collider(CURRENT_COLLIDER, CURRENT_TILE_SIZE);

    const EXPECTED_CELL: IVec2 = IVec2::new(0, 0);
    assert_eq!(
        cell, EXPECTED_CELL,
        "the cell under the collider inside the first tile should be {EXPECTED_CELL:?}, it is {cell:?}"
    );
}

#[test]
fn assert_that_center_of_a_collider_lies_halfway_along_its_width_and_its_height() {
    const CURRENT_COLLIDER: IRect = IRect {
        x: METER,
        y: 2 * METER,
        w: 2 * METER,
        h: 4 * METER,
    };
    let center = calculate_center_collider(CURRENT_COLLIDER);

    const EXPECTED_CENTER: IVec2 = IVec2::new(2 * METER, 4 * METER);
    assert_eq!(
        center, EXPECTED_CENTER,
        "the center of the collider should be {EXPECTED_CENTER:?}, it is {center:?}"
    );
}

#[test]
fn assert_that_center_of_collider_without_size_is_its_corner() {
    const CURRENT_COLLIDER: IRect = IRect {
        x: 3 * METER,
        y: 5 * METER,
        w: 0,
        h: 0,
    };
    let center = calculate_center_collider(CURRENT_COLLIDER);

    const EXPECTED_CENTER: IVec2 = IVec2::new(3 * METER, 5 * METER);
    assert_eq!(
        center, EXPECTED_CENTER,
        "the center of the collider without a size should be {EXPECTED_CENTER:?}, it is {center:?}"
    );
}

#[test]
fn assert_that_center_of_frect_is_middle_of_its_sides() {
    const CURRENT_FRECT: FRect = FRect {
        x: 2.0,
        y: 4.0,
        w: 6.0,
        h: 8.0,
    };
    let center = calculate_center_frect(CURRENT_FRECT);

    const EXPECTED_CENTER: Vec2 = Vec2::new(5.0, 8.0);
    assert_eq!(
        center, EXPECTED_CENTER,
        "the center of the frect should be {EXPECTED_CENTER:?}, it is {center:?}"
    );
}

#[test]
fn assert_that_center_of_frect_without_size_is_its_corner() {
    const CURRENT_FRECT: FRect = FRect {
        x: 3.0,
        y: 4.0,
        w: 0.0,
        h: 0.0,
    };
    let center = calculate_center_frect(CURRENT_FRECT);

    const EXPECTED_CENTER: Vec2 = Vec2::new(3.0, 4.0);
    assert_eq!(
        center, EXPECTED_CENTER,
        "the center of the frect without a size should be {EXPECTED_CENTER:?}, it is {center:?}"
    );
}

#[test]
fn assert_that_distance_per_tick_is_speed_divided_by_ticks_per_second() {
    const CURRENT_SPEED: i32 = 3 * METER;
    let distance_per_tick = calculate_distance_per_tick(CURRENT_SPEED);

    const EXPECTED_DISTANCE_PER_TICK: i32 = METER / 10;
    assert_eq!(
        distance_per_tick, EXPECTED_DISTANCE_PER_TICK,
        "the distance per tick of the speed should be {EXPECTED_DISTANCE_PER_TICK}, it is {distance_per_tick}"
    );
}

#[test]
fn assert_that_irect_without_size_converts_to_frect_without_size() {
    const CURRENT_IRECT: IRect = IRect {
        x: 2 * METER,
        y: 3 * METER,
        w: 0,
        h: 0,
    };
    let frect = convert_irect_to_frect(CURRENT_IRECT, METER);

    const EXPECTED_FRECT: FRect = FRect {
        x: 2.0,
        y: 3.0,
        w: 0.0,
        h: 0.0,
    };
    assert_eq!(
        frect, EXPECTED_FRECT,
        "the frect of the irect without a size should be {EXPECTED_FRECT:?}, it is {frect:?}"
    );
}

#[test]
fn assert_that_screen_position_converts_to_world_place_of_camera() {
    const CURRENT_CAMERA: Camera2D = Camera2D {
        corner: IVec2::new(10, 20),
        zoom_factor: 2.0,
    };
    const CURRENT_POSITION: IVec2 = IVec2::new(100, 50);
    let world_position = get_screen_to_world_2d(CURRENT_POSITION, CURRENT_CAMERA);
    assert!(
        world_position.is_some(),
        "the screen position should convert to a world place"
    );
    let world_position = world_position.unwrap_or_default();

    const EXPECTED_WORLD_POSITION: IVec2 = IVec2::new(60, 45);
    assert_eq!(
        world_position, EXPECTED_WORLD_POSITION,
        "the world place of the screen position should be {EXPECTED_WORLD_POSITION:?}, it is {world_position:?}"
    );
}

#[test]
fn assert_that_screen_position_gives_no_world_place_for_camera_without_zoom() {
    const CURRENT_CAMERA: Camera2D = Camera2D {
        corner: IVec2::new(10, 20),
        zoom_factor: 0.0,
    };
    const CURRENT_POSITION: IVec2 = IVec2::new(100, 50);
    let converted = get_screen_to_world_2d(CURRENT_POSITION, CURRENT_CAMERA).is_some();

    const EXPECTED_CONVERTED: bool = false;
    assert_eq!(
        converted, EXPECTED_CONVERTED,
        "that a camera without zoom converts a screen position should be {EXPECTED_CONVERTED}, it is {converted}"
    );
}

#[test]
fn assert_that_screen_rect_in_world_starts_at_corner_the_camera_looks_at() {
    const CURRENT_CAMERA: Camera2D = Camera2D {
        corner: IVec2::new(10, 20),
        zoom_factor: 2.0,
    };
    const CURRENT_SCREEN_SIZE: IVec2 = IVec2::new(100, 60);
    let screen_rect = calculate_screen_rect_in_world(CURRENT_CAMERA, CURRENT_SCREEN_SIZE);
    assert!(
        screen_rect.is_some(),
        "the screen rect of a camera with a zoom above zero should be calculated"
    );
    let screen_rect = screen_rect.unwrap_or_default();

    const EXPECTED_SCREEN_RECT: IRect = IRect {
        x: 10,
        y: 20,
        w: 50,
        h: 30,
    };
    assert_eq!(
        screen_rect, EXPECTED_SCREEN_RECT,
        "the world rect the screen shows should be {EXPECTED_SCREEN_RECT:?}, it is {screen_rect:?}"
    );
}

#[test]
fn assert_that_world_place_converts_to_screen_position_of_camera() {
    const CURRENT_CAMERA: Camera2D = Camera2D {
        corner: IVec2::new(10, 20),
        zoom_factor: 2.0,
    };
    const CURRENT_POSITION: IVec2 = IVec2::new(60, 45);
    let screen_position = get_world_to_screen_2d(CURRENT_POSITION, CURRENT_CAMERA);

    const EXPECTED_SCREEN_POSITION: IVec2 = IVec2::new(100, 50);
    assert_eq!(
        screen_position, EXPECTED_SCREEN_POSITION,
        "the screen position of the world place should be {EXPECTED_SCREEN_POSITION:?}, it is {screen_position:?}"
    );
}

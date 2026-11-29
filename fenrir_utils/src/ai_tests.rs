use glam::IVec2;

use super::{
    calculate_count_cells_grid, find_path_world_coordinates_a_star, get_cell_index,
    get_world_coordinate_grid_cell_center, is_target_cell_within_range,
};
use crate::math::METER;

#[test]
fn assert_that_a_target_one_diagonal_cell_away_is_within_a_range_of_one() {
    const CURRENT_COORDINATE: IVec2 = IVec2::new(2, 2);
    const CURRENT_RANGE: usize = 1;
    const CURRENT_TARGET: IVec2 = IVec2::new(3, 3);
    let within_range =
        is_target_cell_within_range(CURRENT_COORDINATE, CURRENT_TARGET, CURRENT_RANGE);

    const EXPECTED_WITHIN_RANGE: bool = true;
    assert_eq!(
        within_range, EXPECTED_WITHIN_RANGE,
        "that the diagonal neighbor is within the range should be {EXPECTED_WITHIN_RANGE}, it is {within_range}"
    );
}

#[test]
fn assert_that_cell_count_of_a_grid_is_its_width_times_its_height() {
    const CURRENT_GRID_SIZE: IVec2 = IVec2::new(4, 3);
    let cell_count = calculate_count_cells_grid(CURRENT_GRID_SIZE);

    const EXPECTED_CELL_COUNT: usize = 12;
    assert_eq!(
        cell_count, EXPECTED_CELL_COUNT,
        "the cell count of the grid should be {EXPECTED_CELL_COUNT}, it is {cell_count}"
    );
}

#[test]
fn assert_that_cell_outside_grid_has_no_index() {
    const CURRENT_CELL: IVec2 = IVec2::new(-1, 0);
    const CURRENT_GRID_SIZE: IVec2 = IVec2::new(3, 2);
    let index_found = get_cell_index(CURRENT_CELL, CURRENT_GRID_SIZE).is_some();

    const EXPECTED_INDEX_FOUND: bool = false;
    assert_eq!(
        index_found, EXPECTED_INDEX_FOUND,
        "that the cell left of the grid has an index should be {EXPECTED_INDEX_FOUND}, it is {index_found}"
    );
}

#[test]
fn assert_that_cell_right_of_grid_has_no_index() {
    const CURRENT_CELL: IVec2 = IVec2::new(3, 1);
    const CURRENT_GRID_SIZE: IVec2 = IVec2::new(3, 2);
    let index_found = get_cell_index(CURRENT_CELL, CURRENT_GRID_SIZE).is_some();

    const EXPECTED_INDEX_FOUND: bool = false;
    assert_eq!(
        index_found, EXPECTED_INDEX_FOUND,
        "that the cell right of the grid has an index should be {EXPECTED_INDEX_FOUND}, it is {index_found}"
    );
}

#[test]
fn assert_that_grid_without_rows_holds_no_cells() {
    const CURRENT_GRID_SIZE: IVec2 = IVec2::new(4, 0);
    let cell_count = calculate_count_cells_grid(CURRENT_GRID_SIZE);

    const EXPECTED_CELL_COUNT: usize = 0;
    assert_eq!(
        cell_count, EXPECTED_CELL_COUNT,
        "the cell count of a grid without rows should be {EXPECTED_CELL_COUNT}, it is {cell_count}"
    );
}

#[test]
fn assert_that_index_of_a_cell_counts_rows_above_it_and_columns_before_it() {
    const CURRENT_CELL: IVec2 = IVec2::new(2, 1);
    const CURRENT_GRID_SIZE: IVec2 = IVec2::new(4, 3);
    let index_cell = get_cell_index(CURRENT_CELL, CURRENT_GRID_SIZE);
    assert!(
        index_cell.is_some(),
        "the cell inside the grid should have an index"
    );
    let index_cell = index_cell.unwrap_or_default();

    const EXPECTED_INDEX: usize = 6;
    assert_eq!(
        index_cell, EXPECTED_INDEX,
        "the index of the cell should be {EXPECTED_INDEX}, it is {index_cell}"
    );
}

#[test]
fn assert_that_no_path_leads_to_blocked_goal() {
    let current_walkable = [true, true, false];

    const CURRENT_GRID_SIZE: IVec2 = IVec2::new(3, 1);
    const CURRENT_TOP_LEFT: IVec2 = IVec2::new(0, 0);
    const CURRENT_CELL_SIZE: i32 = METER;
    const CURRENT_FROM: IVec2 = IVec2::new(CURRENT_CELL_SIZE / 2, CURRENT_CELL_SIZE / 2);
    const CURRENT_TO: IVec2 = IVec2::new(
        2 * CURRENT_CELL_SIZE + CURRENT_CELL_SIZE / 2,
        CURRENT_CELL_SIZE / 2,
    );
    let path_found = find_path_world_coordinates_a_star(
        CURRENT_TOP_LEFT,
        CURRENT_GRID_SIZE,
        IVec2::new(CURRENT_CELL_SIZE, CURRENT_CELL_SIZE),
        CURRENT_FROM,
        CURRENT_TO,
        |index| current_walkable.get(index).copied().unwrap_or(false),
    )
    .is_some();

    const EXPECTED_PATH_FOUND: bool = false;
    assert_eq!(
        path_found, EXPECTED_PATH_FOUND,
        "that a path to the blocked goal is found should be {EXPECTED_PATH_FOUND}, it is {path_found}"
    );
}

#[test]
fn assert_that_path_through_an_open_row_passes_every_cell_after_start() {
    let current_walkable = [true, true, true];

    const CURRENT_GRID_SIZE: IVec2 = IVec2::new(3, 1);
    const CURRENT_TOP_LEFT: IVec2 = IVec2::new(0, 0);
    const CURRENT_CELL_SIZE: i32 = METER;
    const CURRENT_FROM: IVec2 = IVec2::new(CURRENT_CELL_SIZE / 2, CURRENT_CELL_SIZE / 2);
    const CURRENT_TO: IVec2 = IVec2::new(
        2 * CURRENT_CELL_SIZE + CURRENT_CELL_SIZE / 2,
        CURRENT_CELL_SIZE / 2,
    );
    let path = find_path_world_coordinates_a_star(
        CURRENT_TOP_LEFT,
        CURRENT_GRID_SIZE,
        IVec2::new(CURRENT_CELL_SIZE, CURRENT_CELL_SIZE),
        CURRENT_FROM,
        CURRENT_TO,
        |index| current_walkable.get(index).copied().unwrap_or(false),
    );
    assert!(
        path.is_some(),
        "a path through the open row should be found"
    );
    let path = path.unwrap_or_default();

    let expected_path = [
        IVec2::new(3 * METER / 2, METER / 2),
        IVec2::new(5 * METER / 2, METER / 2),
    ];
    assert_eq!(
        path, expected_path,
        "the path through the open row should be {expected_path:?}, it is {path:?}"
    );
}

#[test]
fn assert_that_target_two_cells_away_is_not_within_range_of_one() {
    const CURRENT_COORDINATE: IVec2 = IVec2::new(2, 2);
    const CURRENT_RANGE: usize = 1;
    const CURRENT_TARGET: IVec2 = IVec2::new(4, 2);
    let within_range =
        is_target_cell_within_range(CURRENT_COORDINATE, CURRENT_TARGET, CURRENT_RANGE);

    const EXPECTED_WITHIN_RANGE: bool = false;
    assert_eq!(
        within_range, EXPECTED_WITHIN_RANGE,
        "that the target two cells away is within the range of one should be {EXPECTED_WITHIN_RANGE}, it is {within_range}"
    );
}

#[test]
fn assert_that_world_coordinate_of_a_cell_is_its_center() {
    const CURRENT_CELL: IVec2 = IVec2::new(1, 2);
    const CURRENT_CELL_SIZE: i32 = 2 * METER;
    const CURRENT_TOP_LEFT: IVec2 = IVec2::new(METER, METER);
    let center = get_world_coordinate_grid_cell_center(
        CURRENT_TOP_LEFT,
        CURRENT_CELL,
        IVec2::new(CURRENT_CELL_SIZE, CURRENT_CELL_SIZE),
    );

    const EXPECTED_CENTER: IVec2 = IVec2::new(4 * METER, 6 * METER);
    assert_eq!(
        center, EXPECTED_CENTER,
        "the world coordinate of the center of the cell should be {EXPECTED_CENTER:?}, it is {center:?}"
    );
}

#[test]
fn assert_that_world_coordinate_of_first_cell_lies_half_a_cell_from_grid_corner() {
    const CURRENT_CELL: IVec2 = IVec2::new(0, 0);
    const CURRENT_CELL_SIZE: i32 = METER;
    const CURRENT_TOP_LEFT: IVec2 = IVec2::new(METER, 2 * METER);
    let world_coordinate = get_world_coordinate_grid_cell_center(
        CURRENT_TOP_LEFT,
        CURRENT_CELL,
        IVec2::new(CURRENT_CELL_SIZE, CURRENT_CELL_SIZE),
    );

    const EXPECTED_WORLD_COORDINATE: IVec2 = IVec2::new(3 * METER / 2, 5 * METER / 2);
    assert_eq!(
        world_coordinate, EXPECTED_WORLD_COORDINATE,
        "the world coordinate of the first cell should be {EXPECTED_WORLD_COORDINATE:?}, it is {world_coordinate:?}"
    );
}

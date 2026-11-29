//! Grid helpers and A* path finding.

use glam::IVec2;

use crate::physics::check_collision_point_rec;
use crate::types::IRect;

/// Returns how many cells a grid holds.
#[must_use]
#[expect(
    clippy::cast_sign_loss,
    reason = "a grid size is never negative, so the cell count is never negative"
)]
pub const fn calculate_count_cells_grid(grid_size: IVec2) -> usize {
    (grid_size.x * grid_size.y) as usize
}

/// How far the A* search has come with a cell of the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SearchCellStateKind {
    /// The search has not reached the cell yet.
    Unreached,
    /// The cell is reached and waits to be expanded.
    Open,
    /// The cell is expanded.
    Closed,
}

/// What the A* search knows of a cell of the grid.
#[derive(Clone, Copy, Debug)]
struct SearchCell {
    /// The index of the cell the search reached this cell from, or -1 before it is reached.
    came_from: i32,
    /// The cost of the cheapest way found from the start to this cell.
    cost: i32,
    /// How far the search has come with the cell.
    state: SearchCellStateKind,
}

/// Finds the shortest path over the walkable cells of a grid, as the world centers of the cells
/// after the start cell up to and including the goal cell.
///
/// `is_walkable` tells whether the cell at an index of the grid can be walked.
///
/// Returns `None` when the start or the goal lies outside the grid, the goal is not walkable, or
/// no path reaches it.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "cell indices of a grid fit an i32, and cells inside the grid have no negative coordinate"
)]
pub fn find_path_world_coordinates_a_star(
    top_left_world_position_grid: IVec2,
    grid_size: IVec2,
    cell_size: IVec2,
    from_position_world: IVec2,
    to_position_world: IVec2,
    is_walkable: impl Fn(usize) -> bool,
) -> Option<Vec<IVec2>> {
    let count_cells_grid = calculate_count_cells_grid(grid_size);

    let columns = grid_size.x;
    let rows = grid_size.y;
    let grid_world = IRect::new(
        top_left_world_position_grid.x,
        top_left_world_position_grid.y,
        columns * cell_size.x,
        rows * cell_size.y,
    );
    let start_is_in_grid = check_collision_point_rec(from_position_world, grid_world);
    let goal_is_in_grid = check_collision_point_rec(to_position_world, grid_world);
    if !start_is_in_grid || !goal_is_in_grid {
        return None;
    }

    let cell_start = (from_position_world - top_left_world_position_grid) / cell_size;
    let cell_goal = (to_position_world - top_left_world_position_grid) / cell_size;

    let index_start = (cell_start.y * columns + cell_start.x) as usize;
    let index_goal = (cell_goal.y * columns + cell_goal.x) as usize;

    if !is_walkable(index_goal) {
        return None;
    }

    const COST_MAX: i32 = i32::MAX;
    let mut cells = vec![
        SearchCell {
            came_from: -1,
            cost: COST_MAX,
            state: SearchCellStateKind::Unreached,
        };
        count_cells_grid
    ];

    let cell_of_the_start = cells.get_mut(index_start)?;
    cell_of_the_start.cost = 0;
    cell_of_the_start.state = SearchCellStateKind::Open;

    let grid_cells = IRect::new(0, 0, columns, rows);
    loop {
        let mut index_best = None;
        let mut cost_best = COST_MAX;
        for (index, cell) in cells.iter().enumerate() {
            if cell.state != SearchCellStateKind::Open {
                continue;
            }

            let column = index as i32 % columns;
            let row = index as i32 / columns;
            let estimate = cell.cost + (column - cell_goal.x).abs() + (row - cell_goal.y).abs();
            if estimate < cost_best {
                cost_best = estimate;
                index_best = Some(index);
            }
        }

        let index_best = index_best?;
        if index_best == index_goal {
            break;
        }

        let search_cell_best = cells.get_mut(index_best)?;
        search_cell_best.state = SearchCellStateKind::Closed;
        let cost_neighbor = search_cell_best.cost + 1;
        let cell_best = IVec2::new(index_best as i32 % columns, index_best as i32 / columns);

        const NEIGHBOR_STEPS: [IVec2; 4] = [
            IVec2::new(1, 0),
            IVec2::new(-1, 0),
            IVec2::new(0, 1),
            IVec2::new(0, -1),
        ];
        for step in NEIGHBOR_STEPS {
            let cell_neighbor = cell_best + step;
            if !check_collision_point_rec(cell_neighbor, grid_cells) {
                continue;
            }

            let index_neighbor = (cell_neighbor.y * columns + cell_neighbor.x) as usize;
            if !is_walkable(index_neighbor) {
                continue;
            }

            let Some(neighbor) = cells.get_mut(index_neighbor) else {
                continue;
            };
            if neighbor.state == SearchCellStateKind::Closed || cost_neighbor >= neighbor.cost {
                continue;
            }

            neighbor.cost = cost_neighbor;
            neighbor.came_from = index_best as i32;
            neighbor.state = SearchCellStateKind::Open;
        }
    }

    let mut result = Vec::new();
    let mut index = index_goal;
    while index != index_start {
        let column = index as i32 % columns;
        let row = index as i32 / columns;
        result.push(get_world_coordinate_grid_cell_center(
            top_left_world_position_grid,
            IVec2::new(column, row),
            cell_size,
        ));
        index = usize::try_from(cells.get(index)?.came_from).ok()?;
    }
    result.reverse();

    Some(result)
}

/// Returns the index of a cell in a grid, or `None` when the cell lies outside the grid.
#[must_use]
#[expect(
    clippy::cast_sign_loss,
    reason = "a cell inside the grid has no negative coordinate"
)]
pub const fn get_cell_index(cell: IVec2, grid_size: IVec2) -> Option<usize> {
    let grid = IRect {
        x: 0,
        y: 0,
        w: grid_size.x,
        h: grid_size.y,
    };
    if !check_collision_point_rec(cell, grid) {
        return None;
    }

    Some((cell.y * grid_size.x + cell.x) as usize)
}

/// Returns the world position of the center of a grid cell.
#[must_use]
pub fn get_world_coordinate_grid_cell_center(
    top_left_world_position_grid: IVec2,
    grid_cell: IVec2,
    cell_size: IVec2,
) -> IVec2 {
    top_left_world_position_grid + grid_cell * cell_size + cell_size / 2
}

/// Returns whether a target cell lies within a square range around the current cell.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "a range in cells always fits an i32"
)]
pub fn is_target_cell_within_range(
    current_coordinate: IVec2,
    target_coordinate: IVec2,
    range_max: usize,
) -> bool {
    let range = range_max as i32;
    let square_within_range = IRect::new(
        current_coordinate.x - range,
        current_coordinate.y - range,
        2 * range + 1,
        2 * range + 1,
    );

    check_collision_point_rec(target_coordinate, square_within_range)
}

#[cfg(test)]
#[path = "ai_tests.rs"]
mod tests;

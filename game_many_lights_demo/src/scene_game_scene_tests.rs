use fenrir_utils::graphics::SpriteInstance;
use fenrir_utils::math::calculate_distance_per_tick;
use fenrir_utils::physics::{TICKS_PER_SECOND, check_collision_recs};
use fenrir_utils::types::IRect;
use glam::IVec2;

use crate::core_entities::{Light, Wall, WallDirectionKind};
use crate::core_game_info::GameInfo;
use crate::core_game_settings::convert_meters_to_world_units as meters;
use crate::core_input::InputCommand;
use crate::core_rendering::describe_render_configuration;
use crate::scene_game::{
    CAVE_HEIGHT, CAVE_WIDTH, EDGE_WALL_MAX, calculate_atan2_as_odin, set_start_of_inner_walls,
};
use crate::test_helper::{
    read_reach_of_light_id, read_world_state_of_game, replace_lights_of_world,
    run_update_with_commands,
};
use crate::{draw, set_up_a_new_world, setup_game, take_previous_tick_of_world, try_set_up_game};

#[must_use]
#[expect(
    clippy::cast_sign_loss,
    reason = "the distances of the tests are positive"
)]
fn calculate_ticks_until_wall_covers_distance(
    distance: i32,
    wall_speed_meters_per_second: i32,
) -> usize {
    let wall_distance_per_tick = calculate_distance_per_tick(wall_speed_meters_per_second);

    ((distance + wall_distance_per_tick - 1) / wall_distance_per_tick) as usize
}

/// An edge wall of the cave, in the order the world holds them.
#[derive(Clone, Copy, Debug)]
enum EdgeWallOfTest {
    Top,
    Bottom,
    Left,
    Right,
}

/// Sets up a world without lights, runs a second of ticks and checks that an edge wall stays
/// where it starts.
fn assert_that_edge_wall_stays_where_it_starts(edge_wall: EdgeWallOfTest) {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    set_up_a_new_world(&mut game);

    let world_state_game_at_the_start = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.light_count = 0;
    let wall_id = match edge_wall {
        EdgeWallOfTest::Top => 0,
        EdgeWallOfTest::Bottom => 1,
        EdgeWallOfTest::Left => 2,
        EdgeWallOfTest::Right => 3,
    };
    let edge_wall_at_the_start = world_state_game_at_the_start
        .walls
        .get(wall_id)
        .map_or_else(IRect::default, |wall| wall.collider);

    const CURRENT_STEPS: usize = TICKS_PER_SECOND as usize;
    run_update_with_commands(&mut game, &[], CURRENT_STEPS);

    let world_state_game = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world stays in the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let expected_edge_wall = edge_wall_at_the_start;
    let collider_of_the_edge_wall = world_state_game
        .walls
        .get(wall_id)
        .map_or_else(IRect::default, |wall| wall.collider);
    assert_eq!(
        collider_of_the_edge_wall, expected_edge_wall,
        "the {edge_wall:?} edge wall should stay at {expected_edge_wall:?} after {CURRENT_STEPS} steps, it is at {collider_of_the_edge_wall:?}"
    );
}

#[test]
fn scene_given_world_has_no_lights_when_a_second_of_ticks_runs_then_top_edge_wall_stays_where_it_starts()
 {
    assert_that_edge_wall_stays_where_it_starts(EdgeWallOfTest::Top);
}

#[test]
fn scene_given_world_has_no_lights_when_a_second_of_ticks_runs_then_bottom_edge_wall_stays_where_it_starts()
 {
    assert_that_edge_wall_stays_where_it_starts(EdgeWallOfTest::Bottom);
}

#[test]
fn scene_given_world_has_no_lights_when_a_second_of_ticks_runs_then_left_edge_wall_stays_where_it_starts()
 {
    assert_that_edge_wall_stays_where_it_starts(EdgeWallOfTest::Left);
}

#[test]
fn scene_given_world_has_no_lights_when_a_second_of_ticks_runs_then_right_edge_wall_stays_where_it_starts()
 {
    assert_that_edge_wall_stays_where_it_starts(EdgeWallOfTest::Right);
}

#[test]
fn scene_given_inner_wall_heads_up_from_its_start_when_it_reaches_10_meters_above_its_start_then_inner_wall_heads_down()
 {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    set_up_a_new_world(&mut game);

    const CURRENT_WALL_START_Y: i32 = meters(20.0);
    const CURRENT_WALL_TURN_Y: i32 = CURRENT_WALL_START_Y - meters(10.0);
    let frames_until_the_wall_turns_back = calculate_ticks_until_wall_covers_distance(
        CURRENT_WALL_START_Y - CURRENT_WALL_TURN_Y,
        game.settings.wall_speed_meters_per_second,
    );
    let game_settings = game.settings;
    let world_state_game_at_the_start = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.light_count = 0;
    if let Some(wall) = world_state_game_at_the_start.walls.get_mut(EDGE_WALL_MAX) {
        const CURRENT_WALL_X: i32 = meters(10.0);
        *wall = Wall::new(IRect::new(
            CURRENT_WALL_X,
            CURRENT_WALL_START_Y,
            game_settings.wall_length,
            game_settings.wall_thickness,
        ));
    }
    world_state_game_at_the_start.wall_count = EDGE_WALL_MAX + 1;
    set_start_of_inner_walls(
        world_state_game_at_the_start
            .walls
            .get_mut(..world_state_game_at_the_start.wall_count)
            .unwrap_or_default(),
    );
    run_update_with_commands(&mut game, &[], frames_until_the_wall_turns_back);

    let world_state_game = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world stays in the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let inner_wall = world_state_game
        .walls
        .get(EDGE_WALL_MAX)
        .copied()
        .unwrap_or_default();

    const EXPECTED_DIRECTION: WallDirectionKind = WallDirectionKind::Down;
    assert_eq!(
        inner_wall.direction, EXPECTED_DIRECTION,
        "the inner wall should head {EXPECTED_DIRECTION:?} after it turns back 10 meters above its start, it heads {:?}",
        inner_wall.direction
    );
}

#[test]
fn scene_given_inner_wall_heads_up_1_meter_below_top_edge_wall_when_it_reaches_top_edge_wall_then_inner_wall_heads_down()
 {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    set_up_a_new_world(&mut game);

    const CURRENT_WALL_TURN_Y: i32 = meters(0.32);
    const CURRENT_WALL_Y: i32 = meters(1.32);
    let frames_until_the_wall_turns_back = calculate_ticks_until_wall_covers_distance(
        CURRENT_WALL_Y - CURRENT_WALL_TURN_Y,
        game.settings.wall_speed_meters_per_second,
    );
    let game_settings = game.settings;
    let world_state_game_at_the_start = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.light_count = 0;
    if let Some(wall) = world_state_game_at_the_start.walls.get_mut(EDGE_WALL_MAX) {
        const CURRENT_WALL_X: i32 = meters(10.0);
        *wall = Wall::new(IRect::new(
            CURRENT_WALL_X,
            CURRENT_WALL_Y,
            game_settings.wall_length,
            game_settings.wall_thickness,
        ));
    }
    world_state_game_at_the_start.wall_count = EDGE_WALL_MAX + 1;
    set_start_of_inner_walls(
        world_state_game_at_the_start
            .walls
            .get_mut(..world_state_game_at_the_start.wall_count)
            .unwrap_or_default(),
    );
    run_update_with_commands(&mut game, &[], frames_until_the_wall_turns_back);

    let world_state_game = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world stays in the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let inner_wall = world_state_game
        .walls
        .get(EDGE_WALL_MAX)
        .copied()
        .unwrap_or_default();

    const EXPECTED_DIRECTION: WallDirectionKind = WallDirectionKind::Down;
    assert_eq!(
        inner_wall.direction, EXPECTED_DIRECTION,
        "the inner wall should head {EXPECTED_DIRECTION:?} after it turns back at the top edge wall, it heads {:?}",
        inner_wall.direction
    );
}

#[test]
fn scene_given_inner_wall_heads_down_from_its_start_when_it_reaches_10_meters_below_its_start_then_inner_wall_heads_up()
 {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    set_up_a_new_world(&mut game);

    const CURRENT_WALL_START_Y: i32 = meters(20.0);
    const CURRENT_WALL_TURN_Y: i32 = CURRENT_WALL_START_Y + meters(10.0);
    let frames_until_the_wall_turns_back = calculate_ticks_until_wall_covers_distance(
        CURRENT_WALL_TURN_Y - CURRENT_WALL_START_Y,
        game.settings.wall_speed_meters_per_second,
    );
    let game_settings = game.settings;
    let world_state_game_at_the_start = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.light_count = 0;
    if let Some(wall) = world_state_game_at_the_start.walls.get_mut(EDGE_WALL_MAX) {
        const CURRENT_WALL_X: i32 = meters(10.0);
        *wall = Wall::new(IRect::new(
            CURRENT_WALL_X,
            CURRENT_WALL_START_Y,
            game_settings.wall_length,
            game_settings.wall_thickness,
        ));
    }
    world_state_game_at_the_start.wall_count = EDGE_WALL_MAX + 1;
    set_start_of_inner_walls(
        world_state_game_at_the_start
            .walls
            .get_mut(..world_state_game_at_the_start.wall_count)
            .unwrap_or_default(),
    );
    if let Some(wall) = world_state_game_at_the_start.walls.get_mut(EDGE_WALL_MAX) {
        const CURRENT_WALL_DIRECTION: WallDirectionKind = WallDirectionKind::Down;
        wall.direction = CURRENT_WALL_DIRECTION;
    }
    run_update_with_commands(&mut game, &[], frames_until_the_wall_turns_back);

    let world_state_game = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world stays in the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let inner_wall = world_state_game
        .walls
        .get(EDGE_WALL_MAX)
        .copied()
        .unwrap_or_default();

    const EXPECTED_DIRECTION: WallDirectionKind = WallDirectionKind::Up;
    assert_eq!(
        inner_wall.direction, EXPECTED_DIRECTION,
        "the inner wall should head {EXPECTED_DIRECTION:?} after it turns back 10 meters below its start, it heads {:?}",
        inner_wall.direction
    );
}

#[test]
fn scene_given_inner_wall_heads_down_1_meter_above_bottom_edge_wall_when_it_reaches_bottom_edge_wall_then_inner_wall_heads_up()
 {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    set_up_a_new_world(&mut game);

    const CURRENT_WALL_TURN_Y: i32 = CAVE_HEIGHT - meters(0.32) - meters(0.32);
    const CURRENT_WALL_Y: i32 = CURRENT_WALL_TURN_Y - meters(1.0);
    let frames_until_the_wall_turns_back = calculate_ticks_until_wall_covers_distance(
        CURRENT_WALL_TURN_Y - CURRENT_WALL_Y,
        game.settings.wall_speed_meters_per_second,
    );
    let game_settings = game.settings;
    let world_state_game_at_the_start = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.light_count = 0;
    if let Some(wall) = world_state_game_at_the_start.walls.get_mut(EDGE_WALL_MAX) {
        const CURRENT_WALL_X: i32 = meters(10.0);
        *wall = Wall::new(IRect::new(
            CURRENT_WALL_X,
            CURRENT_WALL_Y,
            game_settings.wall_length,
            game_settings.wall_thickness,
        ));
    }
    world_state_game_at_the_start.wall_count = EDGE_WALL_MAX + 1;
    set_start_of_inner_walls(
        world_state_game_at_the_start
            .walls
            .get_mut(..world_state_game_at_the_start.wall_count)
            .unwrap_or_default(),
    );
    if let Some(wall) = world_state_game_at_the_start.walls.get_mut(EDGE_WALL_MAX) {
        const CURRENT_WALL_DIRECTION: WallDirectionKind = WallDirectionKind::Down;
        wall.direction = CURRENT_WALL_DIRECTION;
    }
    run_update_with_commands(&mut game, &[], frames_until_the_wall_turns_back);

    let world_state_game = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world stays in the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let inner_wall = world_state_game
        .walls
        .get(EDGE_WALL_MAX)
        .copied()
        .unwrap_or_default();

    const EXPECTED_DIRECTION: WallDirectionKind = WallDirectionKind::Up;
    assert_eq!(
        inner_wall.direction, EXPECTED_DIRECTION,
        "the inner wall should head {EXPECTED_DIRECTION:?} after it turns back at the bottom edge wall, it heads {:?}",
        inner_wall.direction
    );
}

#[test]
fn scene_given_inner_wall_heads_up_from_its_start_when_it_reaches_10_meters_above_its_start_then_inner_wall_turns_back_at_that_y()
 {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    set_up_a_new_world(&mut game);

    const CURRENT_WALL_START_Y: i32 = meters(20.0);
    const CURRENT_WALL_TURN_Y: i32 = CURRENT_WALL_START_Y - meters(10.0);
    let frames_until_the_wall_turns_back = calculate_ticks_until_wall_covers_distance(
        CURRENT_WALL_START_Y - CURRENT_WALL_TURN_Y,
        game.settings.wall_speed_meters_per_second,
    );
    let game_settings = game.settings;
    let world_state_game_at_the_start = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.light_count = 0;
    if let Some(wall) = world_state_game_at_the_start.walls.get_mut(EDGE_WALL_MAX) {
        const CURRENT_WALL_X: i32 = meters(10.0);
        *wall = Wall::new(IRect::new(
            CURRENT_WALL_X,
            CURRENT_WALL_START_Y,
            game_settings.wall_length,
            game_settings.wall_thickness,
        ));
    }
    world_state_game_at_the_start.wall_count = EDGE_WALL_MAX + 1;
    set_start_of_inner_walls(
        world_state_game_at_the_start
            .walls
            .get_mut(..world_state_game_at_the_start.wall_count)
            .unwrap_or_default(),
    );
    run_update_with_commands(&mut game, &[], frames_until_the_wall_turns_back);

    let world_state_game = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world stays in the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let inner_wall = world_state_game
        .walls
        .get(EDGE_WALL_MAX)
        .copied()
        .unwrap_or_default();

    const EXPECTED_WALL_Y: i32 = CURRENT_WALL_TURN_Y;
    assert_eq!(
        inner_wall.collider.y, EXPECTED_WALL_Y,
        "the inner wall should turn back at the y {EXPECTED_WALL_Y}, 10 meters above its start, it is at {}",
        inner_wall.collider.y
    );
}

#[test]
fn scene_given_inner_wall_heads_down_from_its_start_when_it_reaches_10_meters_below_its_start_then_inner_wall_turns_back_at_that_y()
 {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    set_up_a_new_world(&mut game);

    const CURRENT_WALL_START_Y: i32 = meters(20.0);
    const CURRENT_WALL_TURN_Y: i32 = CURRENT_WALL_START_Y + meters(10.0);
    let frames_until_the_wall_turns_back = calculate_ticks_until_wall_covers_distance(
        CURRENT_WALL_TURN_Y - CURRENT_WALL_START_Y,
        game.settings.wall_speed_meters_per_second,
    );
    let game_settings = game.settings;
    let world_state_game_at_the_start = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.light_count = 0;
    if let Some(wall) = world_state_game_at_the_start.walls.get_mut(EDGE_WALL_MAX) {
        const CURRENT_WALL_X: i32 = meters(10.0);
        *wall = Wall::new(IRect::new(
            CURRENT_WALL_X,
            CURRENT_WALL_START_Y,
            game_settings.wall_length,
            game_settings.wall_thickness,
        ));
    }
    world_state_game_at_the_start.wall_count = EDGE_WALL_MAX + 1;
    set_start_of_inner_walls(
        world_state_game_at_the_start
            .walls
            .get_mut(..world_state_game_at_the_start.wall_count)
            .unwrap_or_default(),
    );
    if let Some(wall) = world_state_game_at_the_start.walls.get_mut(EDGE_WALL_MAX) {
        const CURRENT_WALL_DIRECTION: WallDirectionKind = WallDirectionKind::Down;
        wall.direction = CURRENT_WALL_DIRECTION;
    }
    run_update_with_commands(&mut game, &[], frames_until_the_wall_turns_back);

    let world_state_game = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world stays in the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let inner_wall = world_state_game
        .walls
        .get(EDGE_WALL_MAX)
        .copied()
        .unwrap_or_default();

    const EXPECTED_WALL_Y: i32 = CURRENT_WALL_TURN_Y;
    assert_eq!(
        inner_wall.collider.y, EXPECTED_WALL_Y,
        "the inner wall should turn back at the y {EXPECTED_WALL_Y}, 10 meters below its start, it is at {}",
        inner_wall.collider.y
    );
}

#[test]
fn scene_given_inner_wall_heads_down_1_meter_above_bottom_edge_wall_when_it_reaches_bottom_edge_wall_then_inner_wall_turns_back_at_top_of_bottom_edge_wall_less_its_thickness()
 {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    set_up_a_new_world(&mut game);

    const CURRENT_WALL_TURN_Y: i32 = CAVE_HEIGHT - meters(0.32) - meters(0.32);
    const CURRENT_WALL_Y: i32 = CURRENT_WALL_TURN_Y - meters(1.0);
    let frames_until_the_wall_turns_back = calculate_ticks_until_wall_covers_distance(
        CURRENT_WALL_TURN_Y - CURRENT_WALL_Y,
        game.settings.wall_speed_meters_per_second,
    );
    let game_settings = game.settings;
    let world_state_game_at_the_start = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.light_count = 0;
    if let Some(wall) = world_state_game_at_the_start.walls.get_mut(EDGE_WALL_MAX) {
        const CURRENT_WALL_X: i32 = meters(10.0);
        *wall = Wall::new(IRect::new(
            CURRENT_WALL_X,
            CURRENT_WALL_Y,
            game_settings.wall_length,
            game_settings.wall_thickness,
        ));
    }
    world_state_game_at_the_start.wall_count = EDGE_WALL_MAX + 1;
    set_start_of_inner_walls(
        world_state_game_at_the_start
            .walls
            .get_mut(..world_state_game_at_the_start.wall_count)
            .unwrap_or_default(),
    );
    if let Some(wall) = world_state_game_at_the_start.walls.get_mut(EDGE_WALL_MAX) {
        const CURRENT_WALL_DIRECTION: WallDirectionKind = WallDirectionKind::Down;
        wall.direction = CURRENT_WALL_DIRECTION;
    }
    run_update_with_commands(&mut game, &[], frames_until_the_wall_turns_back);

    let world_state_game = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world stays in the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let inner_wall = world_state_game
        .walls
        .get(EDGE_WALL_MAX)
        .copied()
        .unwrap_or_default();

    const EXPECTED_WALL_Y: i32 = CURRENT_WALL_TURN_Y;
    assert_eq!(
        inner_wall.collider.y, EXPECTED_WALL_Y,
        "the inner wall should turn back at the y {EXPECTED_WALL_Y}, the top of the bottom edge wall less its thickness, it is at {}",
        inner_wall.collider.y
    );
}

#[test]
fn scene_given_inner_wall_heads_up_1_meter_below_top_edge_wall_when_it_reaches_top_edge_wall_then_inner_wall_turns_back_at_bottom_of_top_edge_wall()
 {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    set_up_a_new_world(&mut game);

    const CURRENT_WALL_TURN_Y: i32 = meters(0.32);
    const CURRENT_WALL_Y: i32 = meters(1.32);
    let frames_until_the_wall_turns_back = calculate_ticks_until_wall_covers_distance(
        CURRENT_WALL_Y - CURRENT_WALL_TURN_Y,
        game.settings.wall_speed_meters_per_second,
    );
    let game_settings = game.settings;
    let world_state_game_at_the_start = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.light_count = 0;
    if let Some(wall) = world_state_game_at_the_start.walls.get_mut(EDGE_WALL_MAX) {
        const CURRENT_WALL_X: i32 = meters(10.0);
        *wall = Wall::new(IRect::new(
            CURRENT_WALL_X,
            CURRENT_WALL_Y,
            game_settings.wall_length,
            game_settings.wall_thickness,
        ));
    }
    world_state_game_at_the_start.wall_count = EDGE_WALL_MAX + 1;
    set_start_of_inner_walls(
        world_state_game_at_the_start
            .walls
            .get_mut(..world_state_game_at_the_start.wall_count)
            .unwrap_or_default(),
    );
    run_update_with_commands(&mut game, &[], frames_until_the_wall_turns_back);

    let world_state_game = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world stays in the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let inner_wall = world_state_game
        .walls
        .get(EDGE_WALL_MAX)
        .copied()
        .unwrap_or_default();

    const EXPECTED_WALL_Y: i32 = CURRENT_WALL_TURN_Y;
    assert_eq!(
        inner_wall.collider.y, EXPECTED_WALL_Y,
        "the inner wall should turn back at the y {EXPECTED_WALL_Y}, the bottom of the top edge wall, it is at {}",
        inner_wall.collider.y
    );
}

/// The speed of the light the bounce tests send into a wall.
const CURRENT_SPEED_OF_THE_BOUNCING_LIGHT: i32 = meters(1.0);
/// How far the light of the corner test moves into the inner wall on the x axis.
const CURRENT_OVERLAP_WIDTH_WITH_THE_CORNER: i32 = meters(0.05);
/// How far the light of the corner test moves into the inner wall on the y axis.
const CURRENT_OVERLAP_HEIGHT_WITH_THE_CORNER: i32 = meters(0.02);
/// How far the light of the edge wall tests moves into the edge wall.
const CURRENT_OVERLAP_WITH_THE_EDGE_WALL: i32 = meters(0.05);

/// The first light of the world after the tick of a test, and the collider it moved to in that
/// tick before the tick pushed it out of what it ran into.
#[derive(Clone, Copy, Debug)]
struct LightAfterTickOfTest {
    light: Light,
    collider_moved: IRect,
}

/// Sets up a light that moves into the corner of an inner wall with a smaller overlap on the y
/// axis than on the x axis, and runs a tick.
#[must_use]
fn set_up_light_in_corner_of_inner_wall_of_test() -> Option<LightAfterTickOfTest> {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    set_up_a_new_world(&mut game);

    let game_settings = game.settings;

    let distance_per_tick_of_the_light =
        calculate_distance_per_tick(CURRENT_SPEED_OF_THE_BOUNCING_LIGHT);

    const CURRENT_WALL_START_Y: i32 = meters(20.0);
    let wall_y_after_the_tick = CURRENT_WALL_START_Y
        - calculate_distance_per_tick(game_settings.wall_speed_meters_per_second);

    const CURRENT_WALL_X: i32 = meters(10.0);
    let light_moved_into_the_corner = IRect::new(
        CURRENT_WALL_X - game_settings.light_size + CURRENT_OVERLAP_WIDTH_WITH_THE_CORNER,
        wall_y_after_the_tick - game_settings.light_size + CURRENT_OVERLAP_HEIGHT_WITH_THE_CORNER,
        game_settings.light_size,
        game_settings.light_size,
    );
    let world_state_game_at_the_start = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world starts in the game scene"
    );
    let world_state_game_at_the_start = world_state_game_at_the_start?;

    if let Some(wall) = world_state_game_at_the_start.walls.get_mut(EDGE_WALL_MAX) {
        *wall = Wall::new(IRect::new(
            CURRENT_WALL_X,
            CURRENT_WALL_START_Y,
            game_settings.wall_length,
            game_settings.wall_thickness,
        ));
    }
    world_state_game_at_the_start.wall_count = EDGE_WALL_MAX + 1;
    set_start_of_inner_walls(
        world_state_game_at_the_start
            .walls
            .get_mut(..world_state_game_at_the_start.wall_count)
            .unwrap_or_default(),
    );
    replace_lights_of_world(
        world_state_game_at_the_start,
        &[Light::new(
            IRect::new(
                light_moved_into_the_corner.x - distance_per_tick_of_the_light,
                light_moved_into_the_corner.y - distance_per_tick_of_the_light,
                game_settings.light_size,
                game_settings.light_size,
            ),
            IVec2::new(
                CURRENT_SPEED_OF_THE_BOUNCING_LIGHT,
                CURRENT_SPEED_OF_THE_BOUNCING_LIGHT,
            ),
            read_reach_of_light_id(0),
        )],
    );

    const CURRENT_TICKS: usize = 1;
    run_update_with_commands(&mut game, &[], CURRENT_TICKS);

    let world_state_game = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world stays in the game scene"
    );
    let world_state_game = world_state_game?;

    Some(LightAfterTickOfTest {
        light: world_state_game.lights.first().copied().unwrap_or_default(),
        collider_moved: light_moved_into_the_corner,
    })
}

#[test]
fn scene_given_light_moves_into_corner_of_inner_wall_with_smaller_overlap_on_y_axis_when_a_tick_runs_then_light_is_pushed_back_only_on_y_axis()
 {
    let Some(light_after_the_tick) = set_up_light_in_corner_of_inner_wall_of_test() else {
        return;
    };

    let light_moved_into_the_corner = light_after_the_tick.collider_moved;
    let expected_light_collider = IRect::new(
        light_moved_into_the_corner.x,
        light_moved_into_the_corner.y - CURRENT_OVERLAP_HEIGHT_WITH_THE_CORNER,
        light_moved_into_the_corner.w,
        light_moved_into_the_corner.h,
    );
    let light = light_after_the_tick.light;
    assert_eq!(
        light.collider, expected_light_collider,
        "the light that hits the corner of the wall {CURRENT_OVERLAP_WIDTH_WITH_THE_CORNER} wide and {CURRENT_OVERLAP_HEIGHT_WITH_THE_CORNER} high should be pushed back only on the y axis to {expected_light_collider:?}, it is at {:?}",
        light.collider
    );
}

#[test]
fn scene_given_light_moves_into_corner_of_inner_wall_with_smaller_overlap_on_y_axis_when_a_tick_runs_then_light_bounces_only_on_y_axis()
 {
    let Some(light_after_the_tick) = set_up_light_in_corner_of_inner_wall_of_test() else {
        return;
    };

    let light = light_after_the_tick.light;

    const EXPECTED_VELOCITY: IVec2 = IVec2::new(
        CURRENT_SPEED_OF_THE_BOUNCING_LIGHT,
        -CURRENT_SPEED_OF_THE_BOUNCING_LIGHT,
    );
    assert_eq!(
        light.velocity, EXPECTED_VELOCITY,
        "the light that hits the corner of the wall {CURRENT_OVERLAP_WIDTH_WITH_THE_CORNER} wide and {CURRENT_OVERLAP_HEIGHT_WITH_THE_CORNER} high should bounce only on the y axis to the velocity {EXPECTED_VELOCITY}, it is {}",
        light.velocity
    );
}

/// Sets up a light that moves down into the bottom edge wall, and runs a tick.
#[must_use]
fn set_up_light_moving_into_bottom_edge_wall_of_test() -> Option<LightAfterTickOfTest> {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    set_up_a_new_world(&mut game);

    let game_settings = game.settings;

    let distance_per_tick_of_the_light =
        calculate_distance_per_tick(CURRENT_SPEED_OF_THE_BOUNCING_LIGHT);
    let top_of_the_bottom_edge_wall = CAVE_HEIGHT - game_settings.edge_thickness;
    let light_y_moved_into_the_wall =
        top_of_the_bottom_edge_wall - game_settings.light_size + CURRENT_OVERLAP_WITH_THE_EDGE_WALL;
    let world_state_game_at_the_start = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world starts in the game scene"
    );
    let world_state_game_at_the_start = world_state_game_at_the_start?;

    world_state_game_at_the_start.wall_count = EDGE_WALL_MAX;

    const CURRENT_LIGHT_X: i32 = meters(10.0);
    replace_lights_of_world(
        world_state_game_at_the_start,
        &[Light::new(
            IRect::new(
                CURRENT_LIGHT_X,
                light_y_moved_into_the_wall - distance_per_tick_of_the_light,
                game_settings.light_size,
                game_settings.light_size,
            ),
            IVec2::new(0, CURRENT_SPEED_OF_THE_BOUNCING_LIGHT),
            read_reach_of_light_id(0),
        )],
    );

    const CURRENT_TICKS: usize = 1;
    run_update_with_commands(&mut game, &[], CURRENT_TICKS);

    let world_state_game = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world stays in the game scene"
    );
    let world_state_game = world_state_game?;

    Some(LightAfterTickOfTest {
        light: world_state_game.lights.first().copied().unwrap_or_default(),
        collider_moved: IRect::new(
            CURRENT_LIGHT_X,
            light_y_moved_into_the_wall,
            game_settings.light_size,
            game_settings.light_size,
        ),
    })
}

#[test]
fn scene_given_light_moves_down_into_bottom_edge_wall_when_a_tick_runs_then_light_is_pushed_back_up()
 {
    let Some(light_after_the_tick) = set_up_light_moving_into_bottom_edge_wall_of_test() else {
        return;
    };

    let light_moved_into_the_wall = light_after_the_tick.collider_moved;
    let expected_light_collider = IRect::new(
        light_moved_into_the_wall.x,
        light_moved_into_the_wall.y - CURRENT_OVERLAP_WITH_THE_EDGE_WALL,
        light_moved_into_the_wall.w,
        light_moved_into_the_wall.h,
    );
    let light = light_after_the_tick.light;
    assert_eq!(
        light.collider, expected_light_collider,
        "the light that moved {CURRENT_OVERLAP_WITH_THE_EDGE_WALL} into the bottom edge wall should be pushed back up to {expected_light_collider:?}, it is at {:?}",
        light.collider
    );
}

#[test]
fn scene_given_light_moves_down_into_bottom_edge_wall_when_a_tick_runs_then_light_bounces_up() {
    let Some(light_after_the_tick) = set_up_light_moving_into_bottom_edge_wall_of_test() else {
        return;
    };

    let light = light_after_the_tick.light;

    const EXPECTED_VELOCITY: IVec2 = IVec2::new(0, -CURRENT_SPEED_OF_THE_BOUNCING_LIGHT);
    assert_eq!(
        light.velocity, EXPECTED_VELOCITY,
        "the light that moved into the bottom edge wall should bounce up to the velocity {EXPECTED_VELOCITY}, it is {}",
        light.velocity
    );
}

/// Sets up a light that moves right into the right edge wall, and runs a tick.
#[must_use]
fn set_up_light_moving_into_right_edge_wall_of_test() -> Option<LightAfterTickOfTest> {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    set_up_a_new_world(&mut game);

    let game_settings = game.settings;

    let distance_per_tick_of_the_light =
        calculate_distance_per_tick(CURRENT_SPEED_OF_THE_BOUNCING_LIGHT);
    let left_of_the_right_edge_wall = CAVE_WIDTH - game_settings.edge_thickness;
    let light_x_moved_into_the_wall =
        left_of_the_right_edge_wall - game_settings.light_size + CURRENT_OVERLAP_WITH_THE_EDGE_WALL;
    let world_state_game_at_the_start = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world starts in the game scene"
    );
    let world_state_game_at_the_start = world_state_game_at_the_start?;

    world_state_game_at_the_start.wall_count = EDGE_WALL_MAX;

    const CURRENT_LIGHT_Y: i32 = meters(10.0);
    replace_lights_of_world(
        world_state_game_at_the_start,
        &[Light::new(
            IRect::new(
                light_x_moved_into_the_wall - distance_per_tick_of_the_light,
                CURRENT_LIGHT_Y,
                game_settings.light_size,
                game_settings.light_size,
            ),
            IVec2::new(CURRENT_SPEED_OF_THE_BOUNCING_LIGHT, 0),
            read_reach_of_light_id(0),
        )],
    );

    const CURRENT_TICKS: usize = 1;
    run_update_with_commands(&mut game, &[], CURRENT_TICKS);

    let world_state_game = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world stays in the game scene"
    );
    let world_state_game = world_state_game?;

    Some(LightAfterTickOfTest {
        light: world_state_game.lights.first().copied().unwrap_or_default(),
        collider_moved: IRect::new(
            light_x_moved_into_the_wall,
            CURRENT_LIGHT_Y,
            game_settings.light_size,
            game_settings.light_size,
        ),
    })
}

#[test]
fn scene_given_light_moves_right_into_right_edge_wall_when_a_tick_runs_then_light_is_pushed_back_left()
 {
    let Some(light_after_the_tick) = set_up_light_moving_into_right_edge_wall_of_test() else {
        return;
    };

    let light_moved_into_the_wall = light_after_the_tick.collider_moved;
    let expected_light_collider = IRect::new(
        light_moved_into_the_wall.x - CURRENT_OVERLAP_WITH_THE_EDGE_WALL,
        light_moved_into_the_wall.y,
        light_moved_into_the_wall.w,
        light_moved_into_the_wall.h,
    );
    let light = light_after_the_tick.light;
    assert_eq!(
        light.collider, expected_light_collider,
        "the light that moved {CURRENT_OVERLAP_WITH_THE_EDGE_WALL} into the right edge wall should be pushed back left to {expected_light_collider:?}, it is at {:?}",
        light.collider
    );
}

#[test]
fn scene_given_light_moves_right_into_right_edge_wall_when_a_tick_runs_then_light_bounces_left() {
    let Some(light_after_the_tick) = set_up_light_moving_into_right_edge_wall_of_test() else {
        return;
    };

    let light = light_after_the_tick.light;

    const EXPECTED_VELOCITY: IVec2 = IVec2::new(-CURRENT_SPEED_OF_THE_BOUNCING_LIGHT, 0);
    assert_eq!(
        light.velocity, EXPECTED_VELOCITY,
        "the light that moved into the right edge wall should bounce left to the velocity {EXPECTED_VELOCITY}, it is {}",
        light.velocity
    );
}

#[test]
fn scene_given_light_moves_in_game_scene_when_p_key_is_pressed_twice_then_light_is_one_step_away_from_its_start()
 {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    set_up_a_new_world(&mut game);

    let game_settings = game.settings;
    let world_state_game_at_the_start = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.wall_count = EDGE_WALL_MAX;

    const CURRENT_LIGHT_SPEED: i32 = meters(1.0);
    const CURRENT_LIGHT_START_X: i32 = meters(10.0);
    const CURRENT_LIGHT_START_Y: i32 = meters(10.0);
    if let Some(light) = world_state_game_at_the_start.lights.get_mut(0) {
        *light = Light::new(
            IRect::new(
                CURRENT_LIGHT_START_X,
                CURRENT_LIGHT_START_Y,
                game_settings.light_size,
                game_settings.light_size,
            ),
            IVec2::new(CURRENT_LIGHT_SPEED, CURRENT_LIGHT_SPEED),
            read_reach_of_light_id(0),
        );
    }

    const CURRENT_LIGHT_COUNT: usize = 1;
    world_state_game_at_the_start.light_count = CURRENT_LIGHT_COUNT;

    const CURRENT_P_KEY_PRESSES: usize = 2;
    run_update_with_commands(
        &mut game,
        &[InputCommand::RequestPauseOnOff],
        CURRENT_P_KEY_PRESSES,
    );

    let world_state_game = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world stays in the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let distance_per_tick_of_the_light = calculate_distance_per_tick(CURRENT_LIGHT_SPEED);
    let expected_light_collider = IRect::new(
        CURRENT_LIGHT_START_X + distance_per_tick_of_the_light,
        CURRENT_LIGHT_START_Y + distance_per_tick_of_the_light,
        game_settings.light_size,
        game_settings.light_size,
    );
    let collider_of_the_first_light = world_state_game
        .lights
        .first()
        .map_or_else(IRect::default, |light| light.collider);
    assert_eq!(
        collider_of_the_first_light, expected_light_collider,
        "the collider of the first light should be {expected_light_collider:?}, one step away from its start, after the demo continues, it is {collider_of_the_first_light:?}"
    );
}

#[test]
fn scene_given_world_is_paused_when_a_second_of_ticks_runs_then_first_light_stays_where_it_was() {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    set_up_a_new_world(&mut game);

    let world_state_game_at_the_start = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    let light_at_the_start = world_state_game_at_the_start
        .lights
        .first()
        .map_or_else(IRect::default, |light| light.collider);

    const CURRENT_P_KEY_PRESSES: usize = 1;
    run_update_with_commands(
        &mut game,
        &[InputCommand::RequestPauseOnOff],
        CURRENT_P_KEY_PRESSES,
    );

    const CURRENT_PAUSED_TICKS: usize = TICKS_PER_SECOND as usize;
    run_update_with_commands(&mut game, &[], CURRENT_PAUSED_TICKS);

    let world_state_game = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world stays in the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let expected_light = light_at_the_start;
    let collider_of_the_first_light = world_state_game
        .lights
        .first()
        .map_or_else(IRect::default, |light| light.collider);
    assert_eq!(
        collider_of_the_first_light, expected_light,
        "the first light should stay at {expected_light:?} while the demo is paused, it is at {collider_of_the_first_light:?}"
    );
}

#[test]
fn scene_given_light_rests_just_above_inner_wall_when_inner_wall_moves_up_into_it_then_light_does_not_overlap_inner_wall()
 {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    set_up_a_new_world(&mut game);

    let game_settings = game.settings;
    let world_state_game_at_the_start = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_WALL_START_Y: i32 = meters(20.0);
    const CURRENT_WALL_X: i32 = meters(10.0);
    if let Some(wall) = world_state_game_at_the_start.walls.get_mut(EDGE_WALL_MAX) {
        *wall = Wall::new(IRect::new(
            CURRENT_WALL_X,
            CURRENT_WALL_START_Y,
            game_settings.wall_length,
            game_settings.wall_thickness,
        ));
    }
    world_state_game_at_the_start.wall_count = EDGE_WALL_MAX + 1;
    set_start_of_inner_walls(
        world_state_game_at_the_start
            .walls
            .get_mut(..world_state_game_at_the_start.wall_count)
            .unwrap_or_default(),
    );

    const CURRENT_LIGHT_X: i32 = CURRENT_WALL_X + meters(0.5);
    const CURRENT_GAP_BETWEEN_THE_LIGHT_AND_THE_WALL: i32 = meters(0.01);
    replace_lights_of_world(
        world_state_game_at_the_start,
        &[Light::new(
            IRect::new(
                CURRENT_LIGHT_X,
                CURRENT_WALL_START_Y
                    - CURRENT_GAP_BETWEEN_THE_LIGHT_AND_THE_WALL
                    - game_settings.light_size,
                game_settings.light_size,
                game_settings.light_size,
            ),
            IVec2::ZERO,
            read_reach_of_light_id(0),
        )],
    );

    const CURRENT_TICKS: usize = 1;
    run_update_with_commands(&mut game, &[], CURRENT_TICKS);

    let world_state_game = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world stays in the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let inner_wall = world_state_game
        .walls
        .get(EDGE_WALL_MAX)
        .copied()
        .unwrap_or_default();
    let light = world_state_game.lights.first().copied().unwrap_or_default();
    let light_overlaps_the_wall = check_collision_recs(light.collider, inner_wall.collider);

    const EXPECTED_LIGHT_OVERLAPS_THE_WALL: bool = false;
    assert_eq!(
        light_overlaps_the_wall, EXPECTED_LIGHT_OVERLAPS_THE_WALL,
        "that the light at {:?} overlaps the inner wall at {:?} that moved up into it should be {EXPECTED_LIGHT_OVERLAPS_THE_WALL}, it is {light_overlaps_the_wall}",
        light.collider, inner_wall.collider
    );
}

#[test]
fn scene_given_world_runs_in_game_scene_when_p_key_is_pressed_then_world_is_paused() {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    set_up_a_new_world(&mut game);

    const CURRENT_P_KEY_PRESSES: usize = 1;
    run_update_with_commands(
        &mut game,
        &[InputCommand::RequestPauseOnOff],
        CURRENT_P_KEY_PRESSES,
    );

    const EXPECTED_PAUSED: bool = true;
    assert_eq!(
        game.paused, EXPECTED_PAUSED,
        "paused should be {EXPECTED_PAUSED} after the p key, it is {}",
        game.paused
    );
}

#[test]
fn scene_given_world_is_paused_when_p_key_is_pressed_again_then_world_is_not_paused() {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    set_up_a_new_world(&mut game);

    const CURRENT_P_KEY_PRESSES: usize = 2;
    run_update_with_commands(
        &mut game,
        &[InputCommand::RequestPauseOnOff],
        CURRENT_P_KEY_PRESSES,
    );

    const EXPECTED_PAUSED: bool = false;
    assert_eq!(
        game.paused, EXPECTED_PAUSED,
        "paused should be {EXPECTED_PAUSED} after the second p key, it is {}",
        game.paused
    );
}

/// The velocity of the torch of the torch tests.
const CURRENT_TORCH_VELOCITY: IVec2 = IVec2::new(meters(1.0), meters(2.0));

/// Sets up a glow with the id 0 and a torch with the id 1 that move, runs a tick and draws a
/// frame, and returns the torches the scene drew.
#[must_use]
fn draw_glow_and_torch_of_test() -> Option<Vec<SpriteInstance>> {
    let mut game = GameInfo::new(describe_render_configuration());
    let game_set_up = try_set_up_game(&mut game);
    assert!(game_set_up, "the demo gets its settings and wall picture");
    set_up_a_new_world(&mut game);

    let game_settings = game.settings;
    let world_state_game_at_the_start = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world starts in the game scene"
    );
    let world_state_game_at_the_start = world_state_game_at_the_start?;

    world_state_game_at_the_start.wall_count = EDGE_WALL_MAX;

    const CURRENT_GLOW_PLACE: IVec2 = IVec2::new(meters(10.0), meters(5.0));
    const CURRENT_GLOW_VELOCITY: IVec2 = IVec2::new(meters(1.0), meters(1.0));
    const CURRENT_TORCH_PLACE: IVec2 = IVec2::new(meters(5.0), meters(5.0));
    replace_lights_of_world(
        world_state_game_at_the_start,
        &[
            Light::new(
                IRect::new(
                    CURRENT_GLOW_PLACE.x,
                    CURRENT_GLOW_PLACE.y,
                    game_settings.light_size,
                    game_settings.light_size,
                ),
                CURRENT_GLOW_VELOCITY,
                read_reach_of_light_id(0),
            ),
            Light::new(
                IRect::new(
                    CURRENT_TORCH_PLACE.x,
                    CURRENT_TORCH_PLACE.y,
                    game_settings.light_size,
                    game_settings.light_size,
                ),
                CURRENT_TORCH_VELOCITY,
                read_reach_of_light_id(1),
            ),
        ],
    );
    take_previous_tick_of_world(
        &mut game.renderer.previous_tick,
        game.current_scene.as_ref(),
    );

    const CURRENT_TICKS: usize = 1;
    run_update_with_commands(&mut game, &[], CURRENT_TICKS);

    const CURRENT_ALPHA_OF_THE_FRAME: f32 = 0.5;
    draw(&mut game, CURRENT_ALPHA_OF_THE_FRAME);

    Some(std::mem::take(&mut game.renderer.light.torches))
}

#[test]
fn scene_given_glow_with_id_0_and_torch_with_id_1_move_when_frame_is_drawn_then_scene_draws_one_torch_for_the_light_with_the_odd_id()
 {
    let Some(torches) = draw_glow_and_torch_of_test() else {
        return;
    };

    let torch_count = torches.len();

    const EXPECTED_TORCH_COUNT: usize = 1;
    assert_eq!(
        torch_count, EXPECTED_TORCH_COUNT,
        "the scene should draw {EXPECTED_TORCH_COUNT} torch, the light with the odd id 1, it draws {torch_count}"
    );
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "as the scene, the velocity of the torch is turned into an angle in f32, far below the size where f32 loses whole units"
)]
fn scene_given_torch_moves_with_its_velocity_when_frame_is_drawn_then_torch_is_turned_in_the_direction_it_moves()
 {
    let Some(torches) = draw_glow_and_torch_of_test() else {
        return;
    };

    let expected_rotation_in_degrees = calculate_atan2_as_odin(
        CURRENT_TORCH_VELOCITY.y as f32,
        CURRENT_TORCH_VELOCITY.x as f32,
    )
    .to_degrees();
    let expected_rotation = expected_rotation_in_degrees.to_radians();
    let rotation_of_the_torch = torches.first().map_or(0.0, |torch| torch.rotation);
    assert_eq!(
        rotation_of_the_torch,
        expected_rotation,
        "the torch that moves with the velocity {CURRENT_TORCH_VELOCITY} should be turned by {expected_rotation_in_degrees} degrees, it is turned by {} degrees",
        rotation_of_the_torch.to_degrees()
    );
}

/// The velocity of the first of two approaching lights.
const CURRENT_VELOCITY_OF_THE_FIRST_APPROACHING_LIGHT: IVec2 = IVec2::new(meters(2.0), 0);
/// The velocity of the other of two approaching lights.
const CURRENT_VELOCITY_OF_THE_OTHER_APPROACHING_LIGHT: IVec2 = IVec2::new(-meters(1.0), 0);
/// How far two lights that swap their velocities overlap after their move.
const CURRENT_OVERLAP_OF_THE_SWAPPING_LIGHTS: i32 = meters(0.05);
/// How far two colliding lights overlap after their move, one more than an even overlap.
const CURRENT_OVERLAP_OF_THE_COLLIDING_LIGHTS: i32 = meters(0.05) + 1;

/// The two lights of the world after the tick of a test, and the colliders they moved to in that
/// tick before the tick pushed them apart.
#[derive(Clone, Copy, Debug)]
struct TwoLightsAfterTickOfTest {
    first_light: Light,
    other_light: Light,
    first_collider_moved: IRect,
    other_collider_moved: IRect,
}

/// Sets up two lights that approach each other and overlap by an overlap after their move, and
/// runs a tick.
#[must_use]
fn set_up_two_approaching_lights_of_test(
    overlap_of_the_lights: i32,
) -> Option<TwoLightsAfterTickOfTest> {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    set_up_a_new_world(&mut game);

    let game_settings = game.settings;

    const CURRENT_FIRST_LIGHT_START: IVec2 = IVec2::new(meters(10.0), meters(10.0));
    let first_light_x_moved = CURRENT_FIRST_LIGHT_START.x
        + calculate_distance_per_tick(CURRENT_VELOCITY_OF_THE_FIRST_APPROACHING_LIGHT.x);
    let other_light_x_moved =
        first_light_x_moved + game_settings.light_size - overlap_of_the_lights;
    let world_state_game_at_the_start = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world starts in the game scene"
    );
    let world_state_game_at_the_start = world_state_game_at_the_start?;

    world_state_game_at_the_start.wall_count = EDGE_WALL_MAX;

    replace_lights_of_world(
        world_state_game_at_the_start,
        &[
            Light::new(
                IRect::new(
                    CURRENT_FIRST_LIGHT_START.x,
                    CURRENT_FIRST_LIGHT_START.y,
                    game_settings.light_size,
                    game_settings.light_size,
                ),
                CURRENT_VELOCITY_OF_THE_FIRST_APPROACHING_LIGHT,
                read_reach_of_light_id(0),
            ),
            Light::new(
                IRect::new(
                    other_light_x_moved
                        - calculate_distance_per_tick(
                            CURRENT_VELOCITY_OF_THE_OTHER_APPROACHING_LIGHT.x,
                        ),
                    CURRENT_FIRST_LIGHT_START.y,
                    game_settings.light_size,
                    game_settings.light_size,
                ),
                CURRENT_VELOCITY_OF_THE_OTHER_APPROACHING_LIGHT,
                read_reach_of_light_id(1),
            ),
        ],
    );

    const CURRENT_TICKS: usize = 1;
    run_update_with_commands(&mut game, &[], CURRENT_TICKS);

    let world_state_game = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world stays in the game scene"
    );
    let world_state_game = world_state_game?;

    Some(TwoLightsAfterTickOfTest {
        first_light: world_state_game.lights.first().copied().unwrap_or_default(),
        other_light: world_state_game.lights.get(1).copied().unwrap_or_default(),
        first_collider_moved: IRect::new(
            first_light_x_moved,
            CURRENT_FIRST_LIGHT_START.y,
            game_settings.light_size,
            game_settings.light_size,
        ),
        other_collider_moved: IRect::new(
            other_light_x_moved,
            CURRENT_FIRST_LIGHT_START.y,
            game_settings.light_size,
            game_settings.light_size,
        ),
    })
}

#[test]
fn scene_given_first_light_runs_into_other_light_when_a_tick_runs_then_first_light_takes_velocity_of_other_light()
 {
    let Some(lights_after_the_tick) =
        set_up_two_approaching_lights_of_test(CURRENT_OVERLAP_OF_THE_SWAPPING_LIGHTS)
    else {
        return;
    };

    let first_light = lights_after_the_tick.first_light;

    const EXPECTED_FIRST_LIGHT_VELOCITY: IVec2 = CURRENT_VELOCITY_OF_THE_OTHER_APPROACHING_LIGHT;
    assert_eq!(
        first_light.velocity, EXPECTED_FIRST_LIGHT_VELOCITY,
        "the first light should take the velocity {EXPECTED_FIRST_LIGHT_VELOCITY} of the light it runs into, it is {}",
        first_light.velocity
    );
}

#[test]
fn scene_given_first_light_runs_into_other_light_when_a_tick_runs_then_other_light_takes_velocity_of_first_light()
 {
    let Some(lights_after_the_tick) =
        set_up_two_approaching_lights_of_test(CURRENT_OVERLAP_OF_THE_SWAPPING_LIGHTS)
    else {
        return;
    };

    let other_light = lights_after_the_tick.other_light;

    const EXPECTED_OTHER_LIGHT_VELOCITY: IVec2 = CURRENT_VELOCITY_OF_THE_FIRST_APPROACHING_LIGHT;
    assert_eq!(
        other_light.velocity, EXPECTED_OTHER_LIGHT_VELOCITY,
        "the other light should take the velocity {EXPECTED_OTHER_LIGHT_VELOCITY} of the light that runs into it, it is {}",
        other_light.velocity
    );
}

#[test]
fn scene_given_two_approaching_lights_overlap_after_their_move_when_a_tick_runs_then_first_light_moves_back_half_the_overlap()
 {
    let Some(lights_after_the_tick) =
        set_up_two_approaching_lights_of_test(CURRENT_OVERLAP_OF_THE_COLLIDING_LIGHTS)
    else {
        return;
    };

    const EXPECTED_SHARE_OF_THE_FIRST_LIGHT: i32 = CURRENT_OVERLAP_OF_THE_COLLIDING_LIGHTS / 2;
    let first_collider_moved = lights_after_the_tick.first_collider_moved;
    let expected_first_light_collider = IRect::new(
        first_collider_moved.x - EXPECTED_SHARE_OF_THE_FIRST_LIGHT,
        first_collider_moved.y,
        first_collider_moved.w,
        first_collider_moved.h,
    );
    let first_light = lights_after_the_tick.first_light;
    assert_eq!(
        first_light.collider, expected_first_light_collider,
        "the first light should move back {EXPECTED_SHARE_OF_THE_FIRST_LIGHT}, half the overlap of {CURRENT_OVERLAP_OF_THE_COLLIDING_LIGHTS}, to {expected_first_light_collider:?}, it is at {:?}",
        first_light.collider
    );
}

#[test]
fn scene_given_two_approaching_lights_overlap_after_their_move_when_a_tick_runs_then_other_light_moves_back_the_rest_of_the_overlap()
 {
    let Some(lights_after_the_tick) =
        set_up_two_approaching_lights_of_test(CURRENT_OVERLAP_OF_THE_COLLIDING_LIGHTS)
    else {
        return;
    };

    const EXPECTED_SHARE_OF_THE_OTHER_LIGHT: i32 =
        CURRENT_OVERLAP_OF_THE_COLLIDING_LIGHTS - CURRENT_OVERLAP_OF_THE_COLLIDING_LIGHTS / 2;
    let other_collider_moved = lights_after_the_tick.other_collider_moved;
    let expected_other_light_collider = IRect::new(
        other_collider_moved.x + EXPECTED_SHARE_OF_THE_OTHER_LIGHT,
        other_collider_moved.y,
        other_collider_moved.w,
        other_collider_moved.h,
    );
    let other_light = lights_after_the_tick.other_light;
    assert_eq!(
        other_light.collider, expected_other_light_collider,
        "the other light should move back {EXPECTED_SHARE_OF_THE_OTHER_LIGHT}, the rest of the overlap of {CURRENT_OVERLAP_OF_THE_COLLIDING_LIGHTS}, to {expected_other_light_collider:?}, it is at {:?}",
        other_light.collider
    );
}

/// The velocity of the first of two overlapping lights that move apart.
const CURRENT_VELOCITY_OF_THE_FIRST_LIGHT_MOVING_APART: IVec2 = IVec2::new(-meters(1.0), 0);
/// The velocity of the other of two overlapping lights that move apart.
const CURRENT_VELOCITY_OF_THE_OTHER_LIGHT_MOVING_APART: IVec2 = IVec2::new(meters(1.0), 0);

/// Sets up two overlapping lights that move apart, runs a tick and returns the first and the
/// other light.
#[must_use]
fn set_up_two_overlapping_lights_moving_apart_of_test() -> Option<[Light; 2]> {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    set_up_a_new_world(&mut game);

    let game_settings = game.settings;
    let world_state_game_at_the_start = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world starts in the game scene"
    );
    let world_state_game_at_the_start = world_state_game_at_the_start?;

    world_state_game_at_the_start.wall_count = EDGE_WALL_MAX;

    const CURRENT_FIRST_LIGHT_START: IVec2 = IVec2::new(meters(10.0), meters(10.0));
    const CURRENT_OVERLAP_OF_THE_LIGHTS_AT_THE_START: i32 = meters(0.2);
    replace_lights_of_world(
        world_state_game_at_the_start,
        &[
            Light::new(
                IRect::new(
                    CURRENT_FIRST_LIGHT_START.x,
                    CURRENT_FIRST_LIGHT_START.y,
                    game_settings.light_size,
                    game_settings.light_size,
                ),
                CURRENT_VELOCITY_OF_THE_FIRST_LIGHT_MOVING_APART,
                read_reach_of_light_id(0),
            ),
            Light::new(
                IRect::new(
                    CURRENT_FIRST_LIGHT_START.x + game_settings.light_size
                        - CURRENT_OVERLAP_OF_THE_LIGHTS_AT_THE_START,
                    CURRENT_FIRST_LIGHT_START.y,
                    game_settings.light_size,
                    game_settings.light_size,
                ),
                CURRENT_VELOCITY_OF_THE_OTHER_LIGHT_MOVING_APART,
                read_reach_of_light_id(1),
            ),
        ],
    );

    const CURRENT_TICKS: usize = 1;
    run_update_with_commands(&mut game, &[], CURRENT_TICKS);

    let world_state_game = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world stays in the game scene"
    );
    let world_state_game = world_state_game?;

    Some([
        world_state_game.lights.first().copied().unwrap_or_default(),
        world_state_game.lights.get(1).copied().unwrap_or_default(),
    ])
}

#[test]
fn scene_given_two_overlapping_lights_move_apart_when_a_tick_runs_then_first_light_keeps_its_velocity()
 {
    let Some([first_light, _other_light]) = set_up_two_overlapping_lights_moving_apart_of_test()
    else {
        return;
    };

    const EXPECTED_FIRST_LIGHT_VELOCITY: IVec2 = CURRENT_VELOCITY_OF_THE_FIRST_LIGHT_MOVING_APART;
    assert_eq!(
        first_light.velocity, EXPECTED_FIRST_LIGHT_VELOCITY,
        "the first light that moves away from the light it overlaps should keep the velocity {EXPECTED_FIRST_LIGHT_VELOCITY}, it is {}",
        first_light.velocity
    );
}

#[test]
fn scene_given_two_overlapping_lights_move_apart_when_a_tick_runs_then_other_light_keeps_its_velocity()
 {
    let Some([_first_light, other_light]) = set_up_two_overlapping_lights_moving_apart_of_test()
    else {
        return;
    };

    const EXPECTED_OTHER_LIGHT_VELOCITY: IVec2 = CURRENT_VELOCITY_OF_THE_OTHER_LIGHT_MOVING_APART;
    assert_eq!(
        other_light.velocity, EXPECTED_OTHER_LIGHT_VELOCITY,
        "the other light that moves away from the light it overlaps should keep the velocity {EXPECTED_OTHER_LIGHT_VELOCITY}, it is {}",
        other_light.velocity
    );
}

#[test]
fn scene_given_world_has_only_top_and_bottom_edge_walls_when_a_tick_runs_then_light_is_one_step_away_from_its_start()
 {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    set_up_a_new_world(&mut game);

    let game_settings = game.settings;
    let world_state_game_at_the_start = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_WALL_COUNT_OF_THE_TOP_AND_THE_BOTTOM_EDGE: usize = 2;
    world_state_game_at_the_start.wall_count = CURRENT_WALL_COUNT_OF_THE_TOP_AND_THE_BOTTOM_EDGE;

    const CURRENT_LIGHT_SPEED: i32 = meters(1.0);
    const CURRENT_LIGHT_START_X: i32 = meters(10.0);
    const CURRENT_LIGHT_START_Y: i32 = meters(10.0);
    if let Some(light) = world_state_game_at_the_start.lights.get_mut(0) {
        *light = Light::new(
            IRect::new(
                CURRENT_LIGHT_START_X,
                CURRENT_LIGHT_START_Y,
                game_settings.light_size,
                game_settings.light_size,
            ),
            IVec2::new(CURRENT_LIGHT_SPEED, CURRENT_LIGHT_SPEED),
            read_reach_of_light_id(0),
        );
    }

    const CURRENT_LIGHT_COUNT: usize = 1;
    world_state_game_at_the_start.light_count = CURRENT_LIGHT_COUNT;

    const CURRENT_TICKS: usize = 1;
    run_update_with_commands(&mut game, &[], CURRENT_TICKS);

    let world_state_game = read_world_state_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world stays in the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let distance_per_tick_of_the_light = calculate_distance_per_tick(CURRENT_LIGHT_SPEED);
    let expected_light_collider = IRect::new(
        CURRENT_LIGHT_START_X + distance_per_tick_of_the_light,
        CURRENT_LIGHT_START_Y + distance_per_tick_of_the_light,
        game_settings.light_size,
        game_settings.light_size,
    );
    let collider_of_the_light = world_state_game
        .lights
        .first()
        .map_or_else(IRect::default, |light| light.collider);
    assert_eq!(
        collider_of_the_light, expected_light_collider,
        "the collider of the light should be {expected_light_collider:?}, one step away from its start, after a tick in a world of {CURRENT_WALL_COUNT_OF_THE_TOP_AND_THE_BOTTOM_EDGE} edge walls, it is {collider_of_the_light:?}"
    );
}

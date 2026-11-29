use fenrir_utils::math::METER;
use fenrir_utils::test_helpers::create_gpu_of_the_test;
use fenrir_utils::types::IRect;

use crate::core_game_info::GameInfo;
use crate::core_game_settings::{SETTINGS_AT_START, convert_meters_to_world_units as meters};
use crate::core_input::InputCommand;
use crate::core_rendering::{GraphicsKind, describe_render_configuration};
use crate::scene_startup::{SCENE_STARTUP_COLLAPSE_TICKS, switch_world_to_scene_startup};
use crate::test_helper::{
    EXPECTED_AI_PADDLE_AT_START, EXPECTED_BALL_AT_START, EXPECTED_GOALS_AI_AT_FIRST_LEVEL,
    EXPECTED_GOALS_PLAYER_AT_FIRST_LEVEL, EXPECTED_LEVEL_AT_FIRST_LEVEL,
    EXPECTED_PLAYER_PADDLE_AT_START, EXPECTED_SCORER_AT_FIRST_LEVEL,
    EXPECTED_STATUS_AT_FIRST_LEVEL, EXPECTED_WINS_AT_FIRST_LEVEL, TITLE_LOG_OF_THE_TESTS,
    build_input_frame, read_world_state_in_game_scene, read_world_state_of_game,
    run_update_with_commands, run_update_with_frames,
};
use crate::{setup_game, try_initialize, update};

#[test]
fn scene_assert_that_ai_paddle_moves_at_speed_of_first_level_after_start_game_is_chosen() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = glam::IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);

    const CURRENT_LEVEL_BEFORE_THE_START: i32 = 3;
    game.level = CURRENT_LEVEL_BEFORE_THE_START;
    switch_world_to_scene_startup(&mut game.current_scene);

    run_update_with_frames(&mut game, &[&[InputCommand::KeyChoose]]);
    run_update_with_commands(&mut game, &[], SCENE_STARTUP_COLLAPSE_TICKS.unsigned_abs());

    if read_world_state_in_game_scene(
        &mut game.current_scene,
        "the game scene starts after the collapse ends",
    )
    .is_none()
    {
        return;
    }

    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state_at_the_end) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the frame of the first level",
    ) else {
        return;
    };

    const EXPECTED_AI_SPEED_AT_THE_FIRST_LEVEL: i32 = meters(2.5);
    assert_eq!(
        world_state_at_the_end.ai_paddle.speed, EXPECTED_AI_SPEED_AT_THE_FIRST_LEVEL,
        "the speed of the ai paddle at the first level should be {EXPECTED_AI_SPEED_AT_THE_FIRST_LEVEL}, it is {}",
        world_state_at_the_end.ai_paddle.speed
    );
}

#[test]
fn scene_assert_that_choosing_start_game_in_startup_menu_builds_walls_around_field() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = glam::IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);

    run_update_with_frames(&mut game, &[&[InputCommand::KeyChoose]]);
    run_update_with_commands(&mut game, &[], SCENE_STARTUP_COLLAPSE_TICKS.unsigned_abs());

    let Some(world_state_game) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the game scene starts after the collapse ends",
    ) else {
        return;
    };

    let walls_at_the_start = [
        world_state_game.wall_above,
        world_state_game.wall_below,
        world_state_game.wall_left,
        world_state_game.wall_right,
    ];

    const EXPECTED_WALLS_AT_START: [IRect; 4] = [
        IRect {
            x: meters(-1.32),
            y: -METER,
            w: meters(21.84),
            h: METER,
        },
        IRect {
            x: meters(-1.32),
            y: meters(10.8),
            w: meters(21.84),
            h: METER,
        },
        IRect {
            x: meters(-1.32),
            y: -METER,
            w: METER,
            h: meters(12.8),
        },
        IRect {
            x: meters(19.52),
            y: -METER,
            w: METER,
            h: meters(12.8),
        },
    ];
    assert_eq!(
        walls_at_the_start, EXPECTED_WALLS_AT_START,
        "the walls above, below, left and right of the field of the game scene at its start should be {EXPECTED_WALLS_AT_START:?}, they are {walls_at_the_start:?}"
    );
}

#[test]
fn scene_assert_that_choosing_start_game_in_startup_menu_places_ai_paddle_at_start() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = glam::IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);

    run_update_with_frames(&mut game, &[&[InputCommand::KeyChoose]]);
    run_update_with_commands(&mut game, &[], SCENE_STARTUP_COLLAPSE_TICKS.unsigned_abs());

    let Some(world_state_game) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the game scene starts after the collapse ends",
    ) else {
        return;
    };

    assert_eq!(
        world_state_game.ai_paddle, EXPECTED_AI_PADDLE_AT_START,
        "the ai paddle of the game scene at its start should be {EXPECTED_AI_PADDLE_AT_START:?}, it is {:?}",
        world_state_game.ai_paddle
    );
}

#[test]
fn scene_assert_that_choosing_start_game_in_startup_menu_places_player_paddle_at_start() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = glam::IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);

    run_update_with_frames(&mut game, &[&[InputCommand::KeyChoose]]);
    run_update_with_commands(&mut game, &[], SCENE_STARTUP_COLLAPSE_TICKS.unsigned_abs());

    let Some(world_state_game) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the game scene starts after the collapse ends",
    ) else {
        return;
    };

    assert_eq!(
        world_state_game.player_paddle, EXPECTED_PLAYER_PADDLE_AT_START,
        "the player paddle of the game scene at its start should be {EXPECTED_PLAYER_PADDLE_AT_START:?}, it is {:?}",
        world_state_game.player_paddle
    );
}

#[test]
fn scene_assert_that_choosing_start_game_in_startup_menu_serves_ball_from_center() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = glam::IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);

    run_update_with_frames(&mut game, &[&[InputCommand::KeyChoose]]);
    run_update_with_commands(&mut game, &[], SCENE_STARTUP_COLLAPSE_TICKS.unsigned_abs());

    let Some(world_state_game) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the game scene starts after the collapse ends",
    ) else {
        return;
    };

    assert_eq!(
        world_state_game.ball, EXPECTED_BALL_AT_START,
        "the ball of the game scene at its start should be {EXPECTED_BALL_AT_START:?}, it is {:?}",
        world_state_game.ball
    );
}

#[test]
fn scene_assert_that_choosing_start_game_in_startup_menu_starts_progress_at_first_level() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = glam::IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);

    const CURRENT_LEVEL_BEFORE_THE_START: i32 = 3;
    game.level = CURRENT_LEVEL_BEFORE_THE_START;

    const CURRENT_WINS_BEFORE_THE_START: i32 = 2;
    game.wins = CURRENT_WINS_BEFORE_THE_START;
    switch_world_to_scene_startup(&mut game.current_scene);

    run_update_with_frames(&mut game, &[&[InputCommand::KeyChoose]]);
    run_update_with_commands(&mut game, &[], SCENE_STARTUP_COLLAPSE_TICKS.unsigned_abs());

    if read_world_state_in_game_scene(
        &mut game.current_scene,
        "the game scene starts after the collapse ends",
    )
    .is_none()
    {
        return;
    }

    assert_eq!(
        game.status, EXPECTED_STATUS_AT_FIRST_LEVEL,
        "the status of the game when the game scene starts should be {EXPECTED_STATUS_AT_FIRST_LEVEL:?}, it is {:?}",
        game.status
    );
    assert_eq!(
        game.goals_ai, EXPECTED_GOALS_AI_AT_FIRST_LEVEL,
        "the goals of the ai when the game scene starts should be {EXPECTED_GOALS_AI_AT_FIRST_LEVEL}, they are {}",
        game.goals_ai
    );
    assert_eq!(
        game.goals_player, EXPECTED_GOALS_PLAYER_AT_FIRST_LEVEL,
        "the goals of the player when the game scene starts should be {EXPECTED_GOALS_PLAYER_AT_FIRST_LEVEL}, they are {}",
        game.goals_player
    );
    assert_eq!(
        game.scorer, EXPECTED_SCORER_AT_FIRST_LEVEL,
        "the scorer when the game scene starts should be {EXPECTED_SCORER_AT_FIRST_LEVEL:?}, it is {:?}",
        game.scorer
    );
    assert_eq!(
        game.level, EXPECTED_LEVEL_AT_FIRST_LEVEL,
        "the level when the game scene starts should be {EXPECTED_LEVEL_AT_FIRST_LEVEL}, it is {}",
        game.level
    );
    assert_eq!(
        game.wins, EXPECTED_WINS_AT_FIRST_LEVEL,
        "the wins when the game scene starts should be {EXPECTED_WINS_AT_FIRST_LEVEL}, they are {}",
        game.wins
    );
}

#[test]
fn scene_assert_that_choosing_start_game_in_startup_menu_switches_to_game_scene_after_collapse() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = glam::IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);

    run_update_with_frames(&mut game, &[&[InputCommand::KeyChoose]]);
    run_update_with_commands(&mut game, &[], SCENE_STARTUP_COLLAPSE_TICKS.unsigned_abs());

    let in_the_game = read_world_state_of_game(&mut game.current_scene).is_some();

    const EXPECTED_IN_THE_GAME: bool = true;
    assert_eq!(
        in_the_game, EXPECTED_IN_THE_GAME,
        "that the game scene starts after the collapse ends should be {EXPECTED_IN_THE_GAME}, it is {in_the_game}"
    );
}

#[test]
fn integration_assert_that_start_game_starts_on_click() {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    let game_initialized = gpu_of_the_test.as_ref().is_some_and(|gpu| {
        try_initialize(
            &mut game,
            TITLE_LOG_OF_THE_TESTS,
            GraphicsKind::Headless(gpu),
        )
        .is_some()
    });
    assert!(
        game_initialized,
        "the game of the test is set up with its window and the fonts that measure the menu"
    );

    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = glam::IVec2::ZERO;

    let input_of_the_click = build_input_frame(&[
        InputCommand::SceneStartupStartGamePointed,
        InputCommand::SceneStartupStartGameSelected,
    ]);

    update(&mut game, &input_of_the_click.commands);
    run_update_with_commands(&mut game, &[], SCENE_STARTUP_COLLAPSE_TICKS.unsigned_abs());

    let in_the_game = read_world_state_of_game(&mut game.current_scene).is_some();

    const EXPECTED_IN_THE_GAME: bool = true;
    assert_eq!(
        in_the_game, EXPECTED_IN_THE_GAME,
        "that the game scene starts after the collapse of the click ends should be {EXPECTED_IN_THE_GAME}, it is {in_the_game}"
    );
}

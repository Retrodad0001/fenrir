use fenrir_utils::test_helpers::create_gpu_of_the_test;

use crate::core_game_info::GameInfo;
use crate::core_input::InputCommand;
use crate::core_logging::stop_logging;
use crate::core_rendering::{GraphicsKind, describe_render_configuration};
use crate::core_scenes::SceneKind;
use crate::test_helper::{
    read_world_state_of_game, run_update_with_commands, start_logging_of_test,
};
use crate::{setup_game, switch_world_to_scene_of_startup, try_set_up_demo};

const CURRENT_START_CHOICES: usize = 1;

#[test]
fn scene_assert_that_camera_zooms_out_when_start_is_chosen() {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    switch_world_to_scene_of_startup(&mut game.current_scene);

    run_update_with_commands(
        &mut game,
        &[InputCommand::SceneStartupStartMenuChosen],
        CURRENT_START_CHOICES,
    );

    const EXPECTED_ZOOM_AFTER_THE_SWITCH: f32 = 0.75;
    assert!(
        game.camera.zoom_factor == EXPECTED_ZOOM_AFTER_THE_SWITCH,
        "the zoom of the camera that follows after the switch should be {EXPECTED_ZOOM_AFTER_THE_SWITCH}, it is {}",
        game.camera.zoom_factor
    );
}

#[test]
fn integration_assert_that_click_on_start_starts_game_scene() {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    start_logging_of_test();

    let demo_set_up = gpu_of_the_test
        .as_ref()
        .is_some_and(|gpu| try_set_up_demo(&mut game, GraphicsKind::Headless(gpu)));
    assert!(demo_set_up, "the demo is set up");

    run_update_with_commands(
        &mut game,
        &[
            InputCommand::SceneStartupStartMenuPointed,
            InputCommand::SceneStartupStartMenuSelected,
        ],
        CURRENT_START_CHOICES,
    );

    let in_the_game = read_world_state_of_game(&mut game.current_scene).is_some();

    const EXPECTED_IN_THE_GAME: bool = true;
    assert_eq!(
        in_the_game, EXPECTED_IN_THE_GAME,
        "that a click on the start item starts the game scene should be {EXPECTED_IN_THE_GAME}, it is {in_the_game}"
    );

    stop_logging();
}

#[test]
fn scene_assert_that_demo_is_not_paused_when_start_is_chosen() {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    switch_world_to_scene_of_startup(&mut game.current_scene);

    run_update_with_commands(
        &mut game,
        &[InputCommand::SceneStartupStartMenuChosen],
        CURRENT_START_CHOICES,
    );

    const EXPECTED_PAUSED_AFTER_THE_SWITCH: bool = false;
    assert_eq!(
        game.paused, EXPECTED_PAUSED_AFTER_THE_SWITCH,
        "that the demo is paused after the switch should be {EXPECTED_PAUSED_AFTER_THE_SWITCH}, it is {}",
        game.paused
    );
}

#[test]
fn scene_assert_that_game_scene_starts_when_start_is_chosen() {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    switch_world_to_scene_of_startup(&mut game.current_scene);

    let in_the_startup_before_the_switch =
        matches!(game.current_scene, Some(SceneKind::Startup(_)));
    assert!(
        in_the_startup_before_the_switch,
        "the world is in the startup scene before start is chosen"
    );

    run_update_with_commands(
        &mut game,
        &[InputCommand::SceneStartupStartMenuChosen],
        CURRENT_START_CHOICES,
    );

    let in_the_startup_after_the_switch = matches!(game.current_scene, Some(SceneKind::Startup(_)));
    let in_the_game = read_world_state_of_game(&mut game.current_scene).is_some();
    let the_game_scene_started = in_the_game && !in_the_startup_after_the_switch;

    const EXPECTED_THE_GAME_SCENE_STARTED: bool = true;
    assert_eq!(
        the_game_scene_started, EXPECTED_THE_GAME_SCENE_STARTED,
        "that the world holds the game scene and no longer the startup scene after start is chosen should be {EXPECTED_THE_GAME_SCENE_STARTED}, it is {the_game_scene_started}"
    );
}

#[test]
fn scene_assert_that_new_world_holds_all_lights_when_start_is_chosen() {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    switch_world_to_scene_of_startup(&mut game.current_scene);

    run_update_with_commands(
        &mut game,
        &[InputCommand::SceneStartupStartMenuChosen],
        CURRENT_START_CHOICES,
    );

    let world_state_game = read_world_state_of_game(&mut game.current_scene);
    assert!(world_state_game.is_some(), "the world is in the game scene");
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const EXPECTED_LIGHT_COUNT: usize = 4000;
    assert_eq!(
        world_state_game.light_count, EXPECTED_LIGHT_COUNT,
        "the light count of the new world should be {EXPECTED_LIGHT_COUNT}, it is {}",
        world_state_game.light_count
    );
}

#[test]
fn scene_assert_that_new_world_holds_all_walls_when_start_is_chosen() {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    switch_world_to_scene_of_startup(&mut game.current_scene);

    run_update_with_commands(
        &mut game,
        &[InputCommand::SceneStartupStartMenuChosen],
        CURRENT_START_CHOICES,
    );

    let world_state_game = read_world_state_of_game(&mut game.current_scene);
    assert!(world_state_game.is_some(), "the world is in the game scene");
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const EXPECTED_WALL_COUNT: usize = 89;
    assert_eq!(
        world_state_game.wall_count, EXPECTED_WALL_COUNT,
        "the wall count of the new world should be {EXPECTED_WALL_COUNT}, it is {}",
        world_state_game.wall_count
    );
}

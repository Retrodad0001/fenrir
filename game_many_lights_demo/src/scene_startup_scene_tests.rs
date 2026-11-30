use std::collections::VecDeque;

use winit::keyboard::KeyCode;

use crate::core_game_info::GameInfo;
use crate::core_input::InputCommand;
use crate::core_input_frame::append_commands_of_key_down;
use crate::core_rendering::describe_render_configuration;
use crate::core_scenes::SceneKind;
use crate::scene_startup::determine_start_item_color_based_on_hover;
use crate::test_helper::run_update_with_commands;
use crate::{setup_game, switch_world_to_scene_of_startup};

#[test]
fn scene_given_startup_scene_when_pointer_is_beside_start_then_start_is_not_hovered() {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    switch_world_to_scene_of_startup(&mut game.current_scene);

    const CURRENT_FRAMES_WITH_THE_POINTER: usize = 1;
    run_update_with_commands(&mut game, &[], CURRENT_FRAMES_WITH_THE_POINTER);

    let scene_state_startup = match &game.current_scene {
        Some(SceneKind::Startup(scene_state)) => Some(scene_state),
        Some(SceneKind::Game(_)) | None => None,
    };
    assert!(
        scene_state_startup.is_some(),
        "the world is in the startup scene"
    );
    let Some(scene_state_startup) = scene_state_startup else {
        return;
    };

    let start_hovered = scene_state_startup.start_hovered;

    const EXPECTED_START_HOVERED: bool = false;
    assert_eq!(
        start_hovered, EXPECTED_START_HOVERED,
        "that start is hovered with the pointer beside it in the startup scene should be {EXPECTED_START_HOVERED}, it is {start_hovered}"
    );
}

#[test]
fn scene_given_startup_scene_when_pointer_is_on_start_then_start_is_hovered() {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    switch_world_to_scene_of_startup(&mut game.current_scene);

    const CURRENT_FRAMES_WITH_THE_POINTER: usize = 1;
    run_update_with_commands(
        &mut game,
        &[InputCommand::SceneStartupStartMenuPointed],
        CURRENT_FRAMES_WITH_THE_POINTER,
    );

    let scene_state_startup = match &game.current_scene {
        Some(SceneKind::Startup(scene_state)) => Some(scene_state),
        Some(SceneKind::Game(_)) | None => None,
    };
    assert!(
        scene_state_startup.is_some(),
        "the world is in the startup scene"
    );
    let Some(scene_state_startup) = scene_state_startup else {
        return;
    };

    let start_hovered = scene_state_startup.start_hovered;

    const EXPECTED_START_HOVERED: bool = true;
    assert_eq!(
        start_hovered, EXPECTED_START_HOVERED,
        "that start is hovered with the pointer on it in the startup scene should be {EXPECTED_START_HOVERED}, it is {start_hovered}"
    );
}

#[test]
fn scene_given_startup_scene_when_pointer_is_on_start_then_start_has_hovered_color() {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    switch_world_to_scene_of_startup(&mut game.current_scene);

    const CURRENT_FRAMES_WITH_THE_POINTER: usize = 1;
    run_update_with_commands(
        &mut game,
        &[InputCommand::SceneStartupStartMenuPointed],
        CURRENT_FRAMES_WITH_THE_POINTER,
    );

    let scene_state_startup = match &game.current_scene {
        Some(SceneKind::Startup(scene_state)) => Some(scene_state),
        Some(SceneKind::Game(_)) | None => None,
    };
    assert!(
        scene_state_startup.is_some(),
        "the world is in the startup scene"
    );
    let Some(scene_state_startup) = scene_state_startup else {
        return;
    };

    let look = game.render_configuration.scene_startup_look;
    let expected_start_color = look.start_hovered_color;
    let start_color = determine_start_item_color_based_on_hover(
        scene_state_startup.start_hovered,
        look.start_color,
        look.start_hovered_color,
    );
    assert_eq!(
        start_color, expected_start_color,
        "the color of start with the pointer on it in the startup scene should be {expected_start_color:?}, it is {start_color:?}"
    );
}

#[test]
fn scene_given_startup_scene_when_mouse_clicks_beside_start_then_world_stays_in_startup_scene() {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    switch_world_to_scene_of_startup(&mut game.current_scene);

    const CURRENT_FRAMES_WITH_THE_CLICK: usize = 1;
    run_update_with_commands(&mut game, &[], CURRENT_FRAMES_WITH_THE_CLICK);

    let in_the_startup = matches!(game.current_scene, Some(SceneKind::Startup(_)));

    const EXPECTED_IN_THE_STARTUP: bool = true;
    assert_eq!(
        in_the_startup, EXPECTED_IN_THE_STARTUP,
        "that the world stays in the startup scene after a click beside start should be {EXPECTED_IN_THE_STARTUP}, it is {in_the_startup}"
    );
}

#[test]
fn scene_given_startup_scene_when_enter_key_is_pressed_then_game_scene_starts() {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    switch_world_to_scene_of_startup(&mut game.current_scene);
    let mut commands = VecDeque::new();

    const CURRENT_KEY: KeyCode = KeyCode::Enter;
    append_commands_of_key_down(&mut commands, CURRENT_KEY);
    let commands: Vec<InputCommand> = commands.into_iter().collect();

    const CURRENT_FRAMES_WITH_THE_KEY: usize = 1;
    run_update_with_commands(&mut game, &commands, CURRENT_FRAMES_WITH_THE_KEY);

    let in_the_game = matches!(game.current_scene, Some(SceneKind::Game(_)));

    const EXPECTED_IN_THE_GAME: bool = true;
    assert_eq!(
        in_the_game, EXPECTED_IN_THE_GAME,
        "that the enter key in the startup scene starts the game scene should be {EXPECTED_IN_THE_GAME}, it is {in_the_game}"
    );
}

#[test]
fn scene_given_startup_scene_when_numpad_enter_key_is_pressed_then_game_scene_starts() {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    switch_world_to_scene_of_startup(&mut game.current_scene);
    let mut commands = VecDeque::new();

    const CURRENT_KEY: KeyCode = KeyCode::NumpadEnter;
    append_commands_of_key_down(&mut commands, CURRENT_KEY);
    let commands: Vec<InputCommand> = commands.into_iter().collect();

    const CURRENT_FRAMES_WITH_THE_KEY: usize = 1;
    run_update_with_commands(&mut game, &commands, CURRENT_FRAMES_WITH_THE_KEY);

    let in_the_game = matches!(game.current_scene, Some(SceneKind::Game(_)));

    const EXPECTED_IN_THE_GAME: bool = true;
    assert_eq!(
        in_the_game, EXPECTED_IN_THE_GAME,
        "that the enter key of the number pad in the startup scene starts the game scene should be {EXPECTED_IN_THE_GAME}, it is {in_the_game}"
    );
}

#[test]
fn scene_given_startup_scene_when_space_key_is_pressed_then_game_scene_starts() {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    switch_world_to_scene_of_startup(&mut game.current_scene);
    let mut commands = VecDeque::new();

    const CURRENT_KEY: KeyCode = KeyCode::Space;
    append_commands_of_key_down(&mut commands, CURRENT_KEY);
    let commands: Vec<InputCommand> = commands.into_iter().collect();

    const CURRENT_FRAMES_WITH_THE_KEY: usize = 1;
    run_update_with_commands(&mut game, &commands, CURRENT_FRAMES_WITH_THE_KEY);

    let in_the_game = matches!(game.current_scene, Some(SceneKind::Game(_)));

    const EXPECTED_IN_THE_GAME: bool = true;
    assert_eq!(
        in_the_game, EXPECTED_IN_THE_GAME,
        "that the space key in the startup scene starts the game scene should be {EXPECTED_IN_THE_GAME}, it is {in_the_game}"
    );
}

#[test]
fn scene_given_startup_scene_when_key_a_is_pressed_then_game_scene_does_not_start() {
    let mut game = GameInfo::new(describe_render_configuration());
    setup_game(&mut game);
    switch_world_to_scene_of_startup(&mut game.current_scene);
    let mut commands = VecDeque::new();

    const CURRENT_KEY: KeyCode = KeyCode::KeyA;
    append_commands_of_key_down(&mut commands, CURRENT_KEY);
    let commands: Vec<InputCommand> = commands.into_iter().collect();

    const CURRENT_FRAMES_WITH_THE_KEY: usize = 1;
    run_update_with_commands(&mut game, &commands, CURRENT_FRAMES_WITH_THE_KEY);

    let in_the_game = matches!(game.current_scene, Some(SceneKind::Game(_)));

    const EXPECTED_IN_THE_GAME: bool = false;
    assert_eq!(
        in_the_game, EXPECTED_IN_THE_GAME,
        "that the key A in the startup scene starts the game scene should be {EXPECTED_IN_THE_GAME}, it is {in_the_game}"
    );
}

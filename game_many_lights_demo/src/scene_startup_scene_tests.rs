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
fn scene_assert_that_pointer_beside_start_does_not_hover_it_in_scene_startup() {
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
fn scene_assert_that_pointer_on_start_hovers_it_in_scene_startup() {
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
fn scene_assert_that_pointer_on_start_changes_its_color_with_the_mouse() {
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
fn scene_assert_that_click_beside_start_does_not_start_game_scene_with_the_mouse() {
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
fn scene_assert_that_enter_starts_game_scene_with_the_keyboard() {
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
fn scene_assert_that_numpad_enter_starts_game_scene_with_the_keyboard() {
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
fn scene_assert_that_space_starts_game_scene_with_the_keyboard() {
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
fn scene_assert_that_letter_key_does_not_start_game_scene_with_the_keyboard() {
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

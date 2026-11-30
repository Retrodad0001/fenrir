use std::collections::VecDeque;

use fenrir_utils::test_helpers::create_gpu_of_the_test;
use glam::{IVec2, Vec2};
use winit::keyboard::KeyCode;

use crate::core_game_info::GameInfo;
use crate::core_input::Input;
use crate::core_rendering::{
    GraphicsKind, calculate_place_on_screen, describe_render_configuration,
};
use crate::core_scenes::SceneKind;
use crate::scene_main_menu::calculate_place_of_start_scene_main_menu;
use crate::test_helper::TITLE_LOG_OF_THE_TESTS;
use crate::{
    append_commands_of_key_down, append_commands_of_pointer_scene_main_menu, try_initialize, update,
};

#[test]
fn render_given_main_menu_is_shown_when_mouse_clicks_on_start_then_game_switches_to_play_scene() {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    let game_initialized = gpu_of_the_test.as_ref().is_some_and(|gpu| {
        try_initialize(
            &mut game,
            TITLE_LOG_OF_THE_TESTS,
            GraphicsKind::Headless(gpu),
        )
    });
    assert!(
        game_initialized,
        "the game of the test is set up with its window and its fonts"
    );

    let projection_size = game.render_configuration.projection_size;
    let font_page = &game.render_configuration.font_page;
    let place_of_start = calculate_place_on_screen(
        calculate_place_of_start_scene_main_menu(
            &font_page.glyphs,
            font_page.line_height,
            projection_size,
        ),
        game.camera,
    );
    let pointer_on_start = Vec2::new(
        place_of_start.x + place_of_start.w / 2.0,
        place_of_start.y + place_of_start.h / 2.0,
    )
    .as_ivec2();
    let mut input_of_the_click = Input::new(VecDeque::new());

    const CURRENT_CLICKED: bool = true;
    append_commands_of_pointer_scene_main_menu(
        &mut input_of_the_click.commands,
        pointer_on_start,
        CURRENT_CLICKED,
        projection_size,
        projection_size,
        &font_page.glyphs,
        font_page.line_height,
        game.camera,
    );
    update(&mut game, &input_of_the_click.commands);

    let in_the_play_scene = matches!(game.current_scene, Some(SceneKind::Play(_)));

    const EXPECTED_IN_THE_PLAY_SCENE: bool = true;
    assert_eq!(
        in_the_play_scene, EXPECTED_IN_THE_PLAY_SCENE,
        "that a click on start switches to the play scene should be {EXPECTED_IN_THE_PLAY_SCENE}, it is {in_the_play_scene}"
    );
}

#[test]
fn render_given_main_menu_is_shown_when_mouse_clicks_outside_start_then_game_stays_in_main_menu() {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    let game_initialized = gpu_of_the_test.as_ref().is_some_and(|gpu| {
        try_initialize(
            &mut game,
            TITLE_LOG_OF_THE_TESTS,
            GraphicsKind::Headless(gpu),
        )
    });
    assert!(
        game_initialized,
        "the game of the test is set up with its window and its fonts"
    );

    let projection_size = game.render_configuration.projection_size;
    let font_page = &game.render_configuration.font_page;
    let mut input_of_the_click = Input::new(VecDeque::new());

    const CURRENT_POINTER_OUTSIDE_START: IVec2 = IVec2::new(0, 0);
    const CURRENT_CLICKED: bool = true;
    append_commands_of_pointer_scene_main_menu(
        &mut input_of_the_click.commands,
        CURRENT_POINTER_OUTSIDE_START,
        CURRENT_CLICKED,
        projection_size,
        projection_size,
        &font_page.glyphs,
        font_page.line_height,
        game.camera,
    );
    update(&mut game, &input_of_the_click.commands);

    let in_the_main_menu = matches!(game.current_scene, Some(SceneKind::MainMenu));

    const EXPECTED_IN_THE_MAIN_MENU: bool = true;
    assert_eq!(
        in_the_main_menu, EXPECTED_IN_THE_MAIN_MENU,
        "that a click at {CURRENT_POINTER_OUTSIDE_START}, outside start, stays in the main menu should be {EXPECTED_IN_THE_MAIN_MENU}, it is {in_the_main_menu}"
    );
}

#[test]
fn render_given_main_menu_is_shown_when_enter_key_is_pressed_then_game_switches_to_play_scene() {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    let game_initialized = gpu_of_the_test.as_ref().is_some_and(|gpu| {
        try_initialize(
            &mut game,
            TITLE_LOG_OF_THE_TESTS,
            GraphicsKind::Headless(gpu),
        )
    });
    assert!(
        game_initialized,
        "the game of the test is set up with its window and its fonts"
    );

    let mut input_of_the_key = Input::new(VecDeque::new());

    const CURRENT_KEY: KeyCode = KeyCode::Enter;
    append_commands_of_key_down(
        &mut input_of_the_key.commands,
        CURRENT_KEY,
        game.current_scene.as_ref(),
    );
    update(&mut game, &input_of_the_key.commands);

    let in_the_play_scene = matches!(game.current_scene, Some(SceneKind::Play(_)));

    const EXPECTED_IN_THE_PLAY_SCENE: bool = true;
    assert_eq!(
        in_the_play_scene, EXPECTED_IN_THE_PLAY_SCENE,
        "that the key {CURRENT_KEY:?} in the main menu switches to the play scene should be {EXPECTED_IN_THE_PLAY_SCENE}, it is {in_the_play_scene}"
    );
}

#[test]
fn render_given_main_menu_is_shown_when_numpad_enter_key_is_pressed_then_game_switches_to_play_scene()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    let game_initialized = gpu_of_the_test.as_ref().is_some_and(|gpu| {
        try_initialize(
            &mut game,
            TITLE_LOG_OF_THE_TESTS,
            GraphicsKind::Headless(gpu),
        )
    });
    assert!(
        game_initialized,
        "the game of the test is set up with its window and its fonts"
    );

    let mut input_of_the_key = Input::new(VecDeque::new());

    const CURRENT_KEY: KeyCode = KeyCode::NumpadEnter;
    append_commands_of_key_down(
        &mut input_of_the_key.commands,
        CURRENT_KEY,
        game.current_scene.as_ref(),
    );
    update(&mut game, &input_of_the_key.commands);

    let in_the_play_scene = matches!(game.current_scene, Some(SceneKind::Play(_)));

    const EXPECTED_IN_THE_PLAY_SCENE: bool = true;
    assert_eq!(
        in_the_play_scene, EXPECTED_IN_THE_PLAY_SCENE,
        "that the key {CURRENT_KEY:?} in the main menu switches to the play scene should be {EXPECTED_IN_THE_PLAY_SCENE}, it is {in_the_play_scene}"
    );
}

#[test]
fn render_given_main_menu_is_shown_when_escape_key_is_pressed_then_game_requests_to_quit() {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    let game_initialized = gpu_of_the_test.as_ref().is_some_and(|gpu| {
        try_initialize(
            &mut game,
            TITLE_LOG_OF_THE_TESTS,
            GraphicsKind::Headless(gpu),
        )
    });
    assert!(
        game_initialized,
        "the game of the test is set up with its window and its fonts"
    );

    let mut input_of_the_key = Input::new(VecDeque::new());

    const CURRENT_KEY: KeyCode = KeyCode::Escape;
    append_commands_of_key_down(
        &mut input_of_the_key.commands,
        CURRENT_KEY,
        game.current_scene.as_ref(),
    );
    update(&mut game, &input_of_the_key.commands);

    let quit_requested = game.quit_requested;

    const EXPECTED_QUIT_REQUESTED: bool = true;
    assert_eq!(
        quit_requested, EXPECTED_QUIT_REQUESTED,
        "that the key {CURRENT_KEY:?} in the main menu requests to quit the game should be {EXPECTED_QUIT_REQUESTED}, it is {quit_requested}"
    );
}

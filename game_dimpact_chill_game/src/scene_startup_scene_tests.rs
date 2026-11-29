use std::collections::VecDeque;

use fenrir_utils::types::{Camera2D, FRect};
use glam::{IVec2, Vec2};
use winit::keyboard::KeyCode;

use crate::core_game_info::GameInfo;
use crate::core_game_settings::SETTINGS_AT_START;
use crate::core_input::InputCommand;
use crate::core_input_frame::{add_commands_of_the_pointer, append_commands_of_key_down};
use crate::scenes::{read_world_state_of_game, switch_world_to_scene_of_startup};
use crate::test_helper::{press_f12_twice_in_scene, run_frames_with_commands};
use crate::view::CAMERA_ZOOM_AT_THE_START;
use crate::{MenuChoiceKind, read_of_menu_choice_kind, setup_game};

/// Sets up a game in the startup scene with the menu items one above the other, start game on
/// top and quit below it.
fn set_up_game_in_scene_startup(game: &mut GameInfo<'_>) {
    setup_game(
        game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_startup(&mut game.current_scene);

    let [start_game, quit] = &mut game.render_configuration.screen_look.startup.menu_choices;
    const CURRENT_LEFT_OF_THE_MENU_ITEMS: f32 = 280.0;
    const CURRENT_TOP_OF_START_GAME: f32 = 200.0;
    const CURRENT_WIDTH_OF_START_GAME: f32 = 120.0;
    const CURRENT_HEIGHT_OF_THE_MENU_ITEMS: f32 = 20.0;
    start_game.place = FRect::new(
        CURRENT_LEFT_OF_THE_MENU_ITEMS,
        CURRENT_TOP_OF_START_GAME,
        CURRENT_WIDTH_OF_START_GAME,
        CURRENT_HEIGHT_OF_THE_MENU_ITEMS,
    );
    const CURRENT_TOP_OF_QUIT: f32 = 240.0;
    const CURRENT_WIDTH_OF_QUIT: f32 = 50.0;
    quit.place = FRect::new(
        CURRENT_LEFT_OF_THE_MENU_ITEMS,
        CURRENT_TOP_OF_QUIT,
        CURRENT_WIDTH_OF_QUIT,
        CURRENT_HEIGHT_OF_THE_MENU_ITEMS,
    );
}

/// Returns the pointer in the middle of a menu item of a game.
#[must_use]
fn calculate_pointer_over_menu_choice(game: &GameInfo<'_>, menu_choice: MenuChoiceKind) -> IVec2 {
    let place = read_of_menu_choice_kind(
        &game.render_configuration.screen_look.startup.menu_choices,
        menu_choice,
    )
    .place;
    Vec2::new(place.x + place.w / 2.0, place.y + place.h / 2.0).as_ivec2()
}

/// Runs a tick of a game with the commands the pointer gives at a place, with or without a click
/// of the left button.
fn run_a_tick_with_the_mouse(game: &mut GameInfo<'_>, pointer: IVec2, mouse_clicked: bool) {
    let mut commands_of_the_pointer = VecDeque::new();
    add_commands_of_the_pointer(
        &mut commands_of_the_pointer,
        game.current_scene.as_ref(),
        pointer,
        mouse_clicked,
        game.places_of_the_buttons,
        game.render_configuration.screen_look.startup.menu_choices,
        game.render_configuration.screen_look.quit_choices,
    );

    const CURRENT_TICKS_WITH_THE_MOUSE: usize = 1;
    run_frames_with_commands(
        game,
        commands_of_the_pointer.make_contiguous(),
        CURRENT_TICKS_WITH_THE_MOUSE,
    );
}

/// Runs a tick of a game with the commands a key gives when it goes down.
fn run_a_tick_with_a_key(game: &mut GameInfo<'_>, key: KeyCode) {
    let mut commands_of_the_key = VecDeque::new();
    append_commands_of_key_down(&mut commands_of_the_key, key);

    const CURRENT_TICKS_WITH_THE_KEY: usize = 1;
    run_frames_with_commands(
        game,
        commands_of_the_key.make_contiguous(),
        CURRENT_TICKS_WITH_THE_KEY,
    );
}

#[test]
fn scene_assert_that_f12_hides_debug_interface_in_scene_startup() {
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_startup(&mut game.current_scene);

    if !press_f12_twice_in_scene(&mut game, "STARTUP") {
        return;
    }

    const EXPECTED_THE_INTERFACE_IS_SHOWN: bool = false;
    assert_eq!(
        game.debug_enabled, EXPECTED_THE_INTERFACE_IS_SHOWN,
        "that the debug interface of the STARTUP scene shows after a second F12 should be {EXPECTED_THE_INTERFACE_IS_SHOWN}, it is {}",
        game.debug_enabled
    );
}

#[test]
fn scene_assert_that_down_marks_quit_in_scene_startup_with_keys() {
    let mut game = GameInfo::default();
    set_up_game_in_scene_startup(&mut game);

    const CURRENT_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::StartGame;
    game.menu_choice = CURRENT_MENU_CHOICE;

    const CURRENT_TICKS_PRESSING_DOWN: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeySelectDown],
        CURRENT_TICKS_PRESSING_DOWN,
    );

    let menu_choice = game.menu_choice;

    const EXPECTED_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::QuitGame;
    assert_eq!(
        menu_choice, EXPECTED_MENU_CHOICE,
        "the marked menu item after down from {CURRENT_MENU_CHOICE:?} should be {EXPECTED_MENU_CHOICE:?}, it is {menu_choice:?}"
    );
}

#[test]
fn scene_assert_that_up_from_start_game_wraps_to_quit_in_scene_startup_with_keys() {
    let mut game = GameInfo::default();
    set_up_game_in_scene_startup(&mut game);

    const CURRENT_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::StartGame;
    game.menu_choice = CURRENT_MENU_CHOICE;

    const CURRENT_TICKS_PRESSING_UP: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeySelectUp],
        CURRENT_TICKS_PRESSING_UP,
    );

    let menu_choice = game.menu_choice;

    const EXPECTED_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::QuitGame;
    assert_eq!(
        menu_choice, EXPECTED_MENU_CHOICE,
        "the marked menu item after up from {CURRENT_MENU_CHOICE:?} should wrap to {EXPECTED_MENU_CHOICE:?}, it is {menu_choice:?}"
    );
}

#[test]
fn scene_assert_that_choose_with_quit_marked_requests_quit_in_scene_startup_with_keys() {
    let mut game = GameInfo::default();
    set_up_game_in_scene_startup(&mut game);

    const CURRENT_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::QuitGame;
    game.menu_choice = CURRENT_MENU_CHOICE;

    const CURRENT_TICKS_CHOOSING: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyChoose],
        CURRENT_TICKS_CHOOSING,
    );

    let quit_requested_by_the_menu =
        game.menu_chosen && game.menu_choice == MenuChoiceKind::QuitGame;

    const EXPECTED_QUIT_REQUESTED_BY_THE_MENU: bool = true;
    assert_eq!(
        quit_requested_by_the_menu, EXPECTED_QUIT_REQUESTED_BY_THE_MENU,
        "that choosing with {CURRENT_MENU_CHOICE:?} marked requests quit should be {EXPECTED_QUIT_REQUESTED_BY_THE_MENU}, it is {quit_requested_by_the_menu}"
    );
}

#[test]
fn scene_assert_that_pointer_over_quit_marks_quit_in_scene_startup_with_the_mouse() {
    let mut game = GameInfo::default();
    set_up_game_in_scene_startup(&mut game);

    const CURRENT_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::StartGame;
    game.menu_choice = CURRENT_MENU_CHOICE;
    let pointer = calculate_pointer_over_menu_choice(&game, MenuChoiceKind::QuitGame);

    const CURRENT_MOUSE_CLICKED: bool = false;
    run_a_tick_with_the_mouse(&mut game, pointer, CURRENT_MOUSE_CLICKED);

    let menu_choice = game.menu_choice;

    const EXPECTED_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::QuitGame;
    assert_eq!(
        menu_choice, EXPECTED_MENU_CHOICE,
        "the marked menu item with the pointer at {pointer} over quit should be {EXPECTED_MENU_CHOICE:?}, it is {menu_choice:?}"
    );
}

#[test]
fn scene_assert_that_pointer_over_start_game_marks_start_game_in_scene_startup_with_the_mouse() {
    let mut game = GameInfo::default();
    set_up_game_in_scene_startup(&mut game);

    const CURRENT_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::QuitGame;
    game.menu_choice = CURRENT_MENU_CHOICE;
    let pointer = calculate_pointer_over_menu_choice(&game, MenuChoiceKind::StartGame);

    const CURRENT_MOUSE_CLICKED: bool = false;
    run_a_tick_with_the_mouse(&mut game, pointer, CURRENT_MOUSE_CLICKED);

    let menu_choice = game.menu_choice;

    const EXPECTED_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::StartGame;
    assert_eq!(
        menu_choice, EXPECTED_MENU_CHOICE,
        "the marked menu item with the pointer at {pointer} over start game should be {EXPECTED_MENU_CHOICE:?}, it is {menu_choice:?}"
    );
}

#[test]
fn scene_assert_that_click_on_start_game_starts_game_scene_in_scene_startup_with_the_mouse() {
    let mut game = GameInfo::default();
    set_up_game_in_scene_startup(&mut game);

    const CURRENT_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::QuitGame;
    game.menu_choice = CURRENT_MENU_CHOICE;
    let pointer = calculate_pointer_over_menu_choice(&game, MenuChoiceKind::StartGame);

    const CURRENT_MOUSE_CLICKED: bool = true;
    run_a_tick_with_the_mouse(&mut game, pointer, CURRENT_MOUSE_CLICKED);

    let in_the_game = read_world_state_of_game(game.current_scene.as_ref()).is_some();

    const EXPECTED_IN_THE_GAME: bool = true;
    assert_eq!(
        in_the_game, EXPECTED_IN_THE_GAME,
        "that the world is in the game scene after a click at {pointer} on start game should be {EXPECTED_IN_THE_GAME}, it is {in_the_game}"
    );
}

#[test]
fn scene_assert_that_click_on_quit_requests_quit_in_scene_startup_with_the_mouse() {
    let mut game = GameInfo::default();
    set_up_game_in_scene_startup(&mut game);

    const CURRENT_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::StartGame;
    game.menu_choice = CURRENT_MENU_CHOICE;
    let pointer = calculate_pointer_over_menu_choice(&game, MenuChoiceKind::QuitGame);

    const CURRENT_MOUSE_CLICKED: bool = true;
    run_a_tick_with_the_mouse(&mut game, pointer, CURRENT_MOUSE_CLICKED);

    let quit_requested_by_the_menu =
        game.menu_chosen && game.menu_choice == MenuChoiceKind::QuitGame;

    const EXPECTED_QUIT_REQUESTED_BY_THE_MENU: bool = true;
    assert_eq!(
        quit_requested_by_the_menu, EXPECTED_QUIT_REQUESTED_BY_THE_MENU,
        "that a click at {pointer} on quit requests quit should be {EXPECTED_QUIT_REQUESTED_BY_THE_MENU}, it is {quit_requested_by_the_menu}"
    );
}

#[test]
fn scene_assert_that_click_outside_menu_items_does_nothing_in_scene_startup_with_the_mouse() {
    let mut game = GameInfo::default();
    set_up_game_in_scene_startup(&mut game);

    const CURRENT_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::StartGame;
    game.menu_choice = CURRENT_MENU_CHOICE;

    const CURRENT_POINTER_OUTSIDE_THE_MENU_ITEMS: IVec2 = IVec2::new(10, 10);
    const CURRENT_MOUSE_CLICKED: bool = true;
    run_a_tick_with_the_mouse(
        &mut game,
        CURRENT_POINTER_OUTSIDE_THE_MENU_ITEMS,
        CURRENT_MOUSE_CLICKED,
    );

    let menu_after_the_click = (game.menu_choice, game.menu_chosen);

    const EXPECTED_MENU_AFTER_THE_CLICK: (MenuChoiceKind, bool) = (CURRENT_MENU_CHOICE, false);
    assert_eq!(
        menu_after_the_click, EXPECTED_MENU_AFTER_THE_CLICK,
        "the marked menu item and whether it is chosen after a click at {CURRENT_POINTER_OUTSIDE_THE_MENU_ITEMS} outside the menu items should be {EXPECTED_MENU_AFTER_THE_CLICK:?}, they are {menu_after_the_click:?}"
    );
}

#[test]
fn scene_assert_that_enter_chooses_the_marked_item_in_scene_startup_with_keys() {
    let mut game = GameInfo::default();
    set_up_game_in_scene_startup(&mut game);

    const CURRENT_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::QuitGame;
    game.menu_choice = CURRENT_MENU_CHOICE;

    const CURRENT_KEY: KeyCode = KeyCode::Enter;
    run_a_tick_with_a_key(&mut game, CURRENT_KEY);

    let quit_requested_by_the_menu =
        game.menu_chosen && game.menu_choice == MenuChoiceKind::QuitGame;

    const EXPECTED_QUIT_REQUESTED_BY_THE_MENU: bool = true;
    assert_eq!(
        quit_requested_by_the_menu, EXPECTED_QUIT_REQUESTED_BY_THE_MENU,
        "that enter with {CURRENT_MENU_CHOICE:?} marked chooses it and requests quit should be {EXPECTED_QUIT_REQUESTED_BY_THE_MENU}, it is {quit_requested_by_the_menu}"
    );
}

#[test]
fn scene_assert_that_numpad_enter_chooses_the_marked_item_in_scene_startup_with_keys() {
    let mut game = GameInfo::default();
    set_up_game_in_scene_startup(&mut game);

    const CURRENT_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::QuitGame;
    game.menu_choice = CURRENT_MENU_CHOICE;

    const CURRENT_KEY: KeyCode = KeyCode::NumpadEnter;
    run_a_tick_with_a_key(&mut game, CURRENT_KEY);

    let quit_requested_by_the_menu =
        game.menu_chosen && game.menu_choice == MenuChoiceKind::QuitGame;

    const EXPECTED_QUIT_REQUESTED_BY_THE_MENU: bool = true;
    assert_eq!(
        quit_requested_by_the_menu, EXPECTED_QUIT_REQUESTED_BY_THE_MENU,
        "that the enter of the numpad with {CURRENT_MENU_CHOICE:?} marked chooses it and requests quit should be {EXPECTED_QUIT_REQUESTED_BY_THE_MENU}, it is {quit_requested_by_the_menu}"
    );
}

#[test]
fn scene_assert_that_space_chooses_the_marked_item_in_scene_startup_with_keys() {
    let mut game = GameInfo::default();
    set_up_game_in_scene_startup(&mut game);

    const CURRENT_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::QuitGame;
    game.menu_choice = CURRENT_MENU_CHOICE;

    const CURRENT_KEY: KeyCode = KeyCode::Space;
    run_a_tick_with_a_key(&mut game, CURRENT_KEY);

    let quit_requested_by_the_menu =
        game.menu_chosen && game.menu_choice == MenuChoiceKind::QuitGame;

    const EXPECTED_QUIT_REQUESTED_BY_THE_MENU: bool = true;
    assert_eq!(
        quit_requested_by_the_menu, EXPECTED_QUIT_REQUESTED_BY_THE_MENU,
        "that space with {CURRENT_MENU_CHOICE:?} marked chooses it and requests quit should be {EXPECTED_QUIT_REQUESTED_BY_THE_MENU}, it is {quit_requested_by_the_menu}"
    );
}

#[test]
fn scene_assert_that_arrow_down_marks_the_next_item_in_scene_startup_with_keys() {
    let mut game = GameInfo::default();
    set_up_game_in_scene_startup(&mut game);

    const CURRENT_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::StartGame;
    game.menu_choice = CURRENT_MENU_CHOICE;

    const CURRENT_KEY: KeyCode = KeyCode::ArrowDown;
    run_a_tick_with_a_key(&mut game, CURRENT_KEY);

    let menu_choice = game.menu_choice;

    const EXPECTED_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::QuitGame;
    assert_eq!(
        menu_choice, EXPECTED_MENU_CHOICE,
        "the marked menu item after the down arrow from {CURRENT_MENU_CHOICE:?} should be {EXPECTED_MENU_CHOICE:?}, it is {menu_choice:?}"
    );
}

#[test]
fn scene_assert_that_s_marks_the_next_item_in_scene_startup_with_keys() {
    let mut game = GameInfo::default();
    set_up_game_in_scene_startup(&mut game);

    const CURRENT_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::StartGame;
    game.menu_choice = CURRENT_MENU_CHOICE;

    const CURRENT_KEY: KeyCode = KeyCode::KeyS;
    run_a_tick_with_a_key(&mut game, CURRENT_KEY);

    let menu_choice = game.menu_choice;

    const EXPECTED_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::QuitGame;
    assert_eq!(
        menu_choice, EXPECTED_MENU_CHOICE,
        "the marked menu item after S from {CURRENT_MENU_CHOICE:?} should be {EXPECTED_MENU_CHOICE:?}, it is {menu_choice:?}"
    );
}

#[test]
fn scene_assert_that_arrow_up_marks_the_previous_item_in_scene_startup_with_keys() {
    let mut game = GameInfo::default();
    set_up_game_in_scene_startup(&mut game);

    const CURRENT_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::QuitGame;
    game.menu_choice = CURRENT_MENU_CHOICE;

    const CURRENT_KEY: KeyCode = KeyCode::ArrowUp;
    run_a_tick_with_a_key(&mut game, CURRENT_KEY);

    let menu_choice = game.menu_choice;

    const EXPECTED_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::StartGame;
    assert_eq!(
        menu_choice, EXPECTED_MENU_CHOICE,
        "the marked menu item after the up arrow from {CURRENT_MENU_CHOICE:?} should be {EXPECTED_MENU_CHOICE:?}, it is {menu_choice:?}"
    );
}

#[test]
fn scene_assert_that_w_marks_the_previous_item_in_scene_startup_with_keys() {
    let mut game = GameInfo::default();
    set_up_game_in_scene_startup(&mut game);

    const CURRENT_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::QuitGame;
    game.menu_choice = CURRENT_MENU_CHOICE;

    const CURRENT_KEY: KeyCode = KeyCode::KeyW;
    run_a_tick_with_a_key(&mut game, CURRENT_KEY);

    let menu_choice = game.menu_choice;

    const EXPECTED_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::StartGame;
    assert_eq!(
        menu_choice, EXPECTED_MENU_CHOICE,
        "the marked menu item after W from {CURRENT_MENU_CHOICE:?} should be {EXPECTED_MENU_CHOICE:?}, it is {menu_choice:?}"
    );
}

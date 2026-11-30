use std::collections::VecDeque;

use fenrir_utils::types::{Camera2D, FRect};
use glam::{IVec2, Vec2};
use winit::keyboard::KeyCode;

use crate::core_game_info::GameInfo;
use crate::core_game_settings::SETTINGS_AT_START;
use crate::core_input::InputCommand;
use crate::core_input_frame::{add_commands_of_the_pointer, append_commands_of_key_down};
use crate::scenes::{read_world_state_of_game, switch_world_to_scene_of_startup};
use crate::test_helper::{
    press_f12_twice_in_scene, run_a_frame_with_debug_interface, run_frames_with_commands,
};
use crate::view::CAMERA_ZOOM_AT_THE_START;
use crate::{MenuChoiceKind, read_of_menu_choice_kind, setup_game};

/// The menu item that is marked before the click outside the menu items.
const MENU_CHOICE_BEFORE_THE_CLICK_OUTSIDE: MenuChoiceKind = MenuChoiceKind::StartGame;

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
fn scene_given_debug_interface_is_shown_in_startup_scene_when_f12_is_pressed_then_debug_interface_is_hidden()
 {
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
fn scene_given_start_game_is_marked_when_select_down_is_pressed_then_quit_is_marked() {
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
fn scene_given_start_game_is_marked_when_select_up_is_pressed_then_marked_item_wraps_to_quit() {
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
fn scene_given_quit_is_marked_when_choose_is_pressed_then_quit_is_requested() {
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
fn scene_given_start_game_is_marked_when_pointer_moves_over_quit_then_quit_is_marked() {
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
fn scene_given_quit_is_marked_when_pointer_moves_over_start_game_then_start_game_is_marked() {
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
fn scene_given_quit_is_marked_when_start_game_is_clicked_then_world_is_in_game_scene() {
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
fn scene_given_start_game_is_marked_when_quit_is_clicked_then_quit_is_requested() {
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

/// The menu of the startup scene after a click.
struct MenuAfterTheClick {
    /// The marked menu item.
    choice: MenuChoiceKind,
    /// Whether the marked menu item is chosen.
    chosen: bool,
}

/// Sets up a game in the startup scene with start game marked and clicks outside the menu items.
///
/// Returns the menu after the click.
#[must_use]
fn click_outside_the_menu_items_with_start_game_marked() -> MenuAfterTheClick {
    let mut game = GameInfo::default();
    set_up_game_in_scene_startup(&mut game);

    game.menu_choice = MENU_CHOICE_BEFORE_THE_CLICK_OUTSIDE;

    const CURRENT_POINTER_OUTSIDE_THE_MENU_ITEMS: IVec2 = IVec2::new(10, 10);
    const CURRENT_MOUSE_CLICKED: bool = true;
    run_a_tick_with_the_mouse(
        &mut game,
        CURRENT_POINTER_OUTSIDE_THE_MENU_ITEMS,
        CURRENT_MOUSE_CLICKED,
    );

    MenuAfterTheClick {
        choice: game.menu_choice,
        chosen: game.menu_chosen,
    }
}

#[test]
fn scene_given_start_game_is_marked_when_click_lands_outside_menu_items_then_start_game_stays_marked()
 {
    let menu_after_the_click = click_outside_the_menu_items_with_start_game_marked();

    const EXPECTED_MENU_CHOICE: MenuChoiceKind = MENU_CHOICE_BEFORE_THE_CLICK_OUTSIDE;
    assert_eq!(
        menu_after_the_click.choice, EXPECTED_MENU_CHOICE,
        "the marked menu item after a click outside the menu items should be {EXPECTED_MENU_CHOICE:?}, it is {:?}",
        menu_after_the_click.choice
    );
}

#[test]
fn scene_given_start_game_is_marked_when_click_lands_outside_menu_items_then_no_menu_item_is_chosen()
 {
    let menu_after_the_click = click_outside_the_menu_items_with_start_game_marked();

    const EXPECTED_CHOSEN: bool = false;
    assert_eq!(
        menu_after_the_click.chosen, EXPECTED_CHOSEN,
        "that a menu item is chosen after a click outside the menu items should be {EXPECTED_CHOSEN}, it is {}",
        menu_after_the_click.chosen
    );
}

#[test]
fn scene_given_startup_scene_without_debug_interface_when_f12_is_pressed_then_debug_interface_is_shown()
 {
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_startup(&mut game.current_scene);
    assert!(
        !game.debug_enabled,
        "the debug interface of the STARTUP scene is hidden before F12"
    );

    const CURRENT_F12_PRESSED: bool = true;
    run_a_frame_with_debug_interface(&mut game, CURRENT_F12_PRESSED, 0, IVec2::new(0, 0));

    const EXPECTED_THE_INTERFACE_IS_SHOWN: bool = true;
    assert_eq!(
        game.debug_enabled, EXPECTED_THE_INTERFACE_IS_SHOWN,
        "that F12 shows the debug interface in the STARTUP scene should be {EXPECTED_THE_INTERFACE_IS_SHOWN}, it is {}",
        game.debug_enabled
    );
}

#[test]
fn scene_given_quit_is_marked_when_enter_is_pressed_then_quit_is_requested() {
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
fn scene_given_quit_is_marked_when_numpad_enter_is_pressed_then_quit_is_requested() {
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
fn scene_given_quit_is_marked_when_space_is_pressed_then_quit_is_requested() {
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
fn scene_given_start_game_is_marked_when_arrow_down_is_pressed_then_quit_is_marked() {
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
fn scene_given_start_game_is_marked_when_s_is_pressed_then_quit_is_marked() {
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
fn scene_given_quit_is_marked_when_arrow_up_is_pressed_then_start_game_is_marked() {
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
fn scene_given_quit_is_marked_when_w_is_pressed_then_start_game_is_marked() {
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

use std::collections::VecDeque;

use fenrir_utils::test_helpers::create_gpu_of_the_test;
use fenrir_utils::types::FRect;
use glam::IVec2;
use winit::keyboard::KeyCode;

use super::{
    SCENE_STARTUP_COLLAPSE_TICKS, SceneStartupMenuChoiceKind, SceneStartupState,
    switch_world_to_scene_startup,
};
use crate::core_game_info::GameInfo;
use crate::core_game_settings::SETTINGS_AT_START;
use crate::core_input::InputCommand;
use crate::core_rendering::{
    GraphicsKind, calculate_places_of_menu_choices, describe_render_configuration,
};
use crate::core_scenes::{CollapseKind, SceneKind};
use crate::test_helper::{
    TITLE_LOG_OF_THE_TESTS, build_input_frame, calculate_pointer_on_menu_choice,
    read_scene_state_in_startup_scene, read_world_state_of_game, run_update_with_commands,
    run_update_with_frames,
};
use crate::{
    MenuChoiceKind, add_commands_of_pointer_on_menu, append_commands_of_key_down, read_menu_choice,
    setup_game, try_initialize, update,
};

#[must_use]
fn build_commands_of_pointer(
    game: &GameInfo<'_>,
    pointer: IVec2,
    clicked: bool,
) -> VecDeque<InputCommand> {
    let mut result = VecDeque::new();
    let font_page = &game.render_configuration.font_page;
    add_commands_of_pointer_on_menu(
        &mut result,
        pointer.as_vec2(),
        clicked,
        game.window_size,
        game.render_configuration.projection_size,
        &game.render_configuration.menu_texts,
        font_page.line_height,
        game.render_configuration.menu_title_y,
        game.render_configuration.menu_item_spacing,
        &font_page.glyphs,
        game.camera,
        game.current_scene.as_ref(),
    );

    result
}

#[must_use]
fn press_key_down_in_startup_menu(
    menu_choice_marked: SceneStartupMenuChoiceKind,
    key: KeyCode,
) -> GameInfo<'static> {
    let mut result = GameInfo::new(describe_render_configuration());
    result.window_size = result.render_configuration.projection_size;
    result.window_pixel_size = IVec2::ZERO;
    setup_game(&mut result, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut result.current_scene);

    if let Some(scene_state_at_the_start) = read_scene_state_in_startup_scene(
        &mut result.current_scene,
        "the world of the test starts in the startup scene",
    ) {
        scene_state_at_the_start.menu_choice = menu_choice_marked;
    }

    let mut commands_of_the_key = VecDeque::new();
    append_commands_of_key_down(&mut commands_of_the_key, key);
    update(&mut result, &commands_of_the_key);

    result
}

#[must_use]
fn try_measure_places_of_menu(places_menu_choices: &[FRect; 2]) -> bool {
    let place_start_game = read_menu_choice(places_menu_choices, MenuChoiceKind::StartGame);
    let result = place_start_game.w > 0.0 && place_start_game.h > 0.0;
    assert!(
        result,
        "the fonts of the game measure start game in the menu, its place is {place_start_game:?}"
    );

    result
}

#[test]
fn scene_given_world_is_in_startup_scene_when_quit_game_is_chosen_with_down_and_choose_keys_then_quit_is_requested()
 {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);

    run_update_with_frames(
        &mut game,
        &[&[InputCommand::KeySelectDown], &[InputCommand::KeyChoose]],
    );

    const EXPECTED_QUIT_REQUESTED: bool = true;
    assert_eq!(
        game.quit_requested, EXPECTED_QUIT_REQUESTED,
        "that quit is requested after quit game is chosen in the startup menu should be {EXPECTED_QUIT_REQUESTED}, it is {}",
        game.quit_requested
    );
}

#[test]
fn scene_given_quit_game_is_marked_in_startup_menu_when_enter_key_is_pressed_then_quit_is_requested()
 {
    const CURRENT_MENU_CHOICE: SceneStartupMenuChoiceKind = SceneStartupMenuChoiceKind::QuitGame;
    const CURRENT_KEY: KeyCode = KeyCode::Enter;
    let game = press_key_down_in_startup_menu(CURRENT_MENU_CHOICE, CURRENT_KEY);

    const EXPECTED_QUIT_REQUESTED: bool = true;
    assert_eq!(
        game.quit_requested, EXPECTED_QUIT_REQUESTED,
        "that quit is requested after the enter key on quit game in the startup menu should be {EXPECTED_QUIT_REQUESTED}, it is {}",
        game.quit_requested
    );
}

#[test]
fn scene_given_quit_game_is_marked_in_startup_menu_when_numpad_enter_key_is_pressed_then_quit_is_requested()
 {
    const CURRENT_MENU_CHOICE: SceneStartupMenuChoiceKind = SceneStartupMenuChoiceKind::QuitGame;
    const CURRENT_KEY: KeyCode = KeyCode::NumpadEnter;
    let game = press_key_down_in_startup_menu(CURRENT_MENU_CHOICE, CURRENT_KEY);

    const EXPECTED_QUIT_REQUESTED: bool = true;
    assert_eq!(
        game.quit_requested, EXPECTED_QUIT_REQUESTED,
        "that quit is requested after the numpad enter key on quit game in the startup menu should be {EXPECTED_QUIT_REQUESTED}, it is {}",
        game.quit_requested
    );
}

#[test]
fn scene_given_quit_game_is_marked_in_startup_menu_when_space_key_is_pressed_then_quit_is_requested()
 {
    const CURRENT_MENU_CHOICE: SceneStartupMenuChoiceKind = SceneStartupMenuChoiceKind::QuitGame;
    const CURRENT_KEY: KeyCode = KeyCode::Space;
    let game = press_key_down_in_startup_menu(CURRENT_MENU_CHOICE, CURRENT_KEY);

    const EXPECTED_QUIT_REQUESTED: bool = true;
    assert_eq!(
        game.quit_requested, EXPECTED_QUIT_REQUESTED,
        "that quit is requested after the space key on quit game in the startup menu should be {EXPECTED_QUIT_REQUESTED}, it is {}",
        game.quit_requested
    );
}

#[test]
fn render_given_startup_menu_is_shown_when_quit_game_is_clicked_then_quit_is_requested() {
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
        "the game of the test is set up with its window and its fonts"
    );

    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    let font_page = &game.render_configuration.font_page;
    let places_menu_choices = calculate_places_of_menu_choices(
        &game.render_configuration.menu_texts,
        &font_page.glyphs,
        font_page.line_height,
        game.render_configuration.projection_size,
        game.render_configuration.menu_title_y,
        game.render_configuration.menu_item_spacing,
    );
    if !try_measure_places_of_menu(&places_menu_choices) {
        return;
    }

    const CURRENT_MENU_CHOICE_CLICKED: MenuChoiceKind = MenuChoiceKind::QuitGame;
    const CURRENT_CLICKED: bool = true;
    let commands_of_the_click = build_commands_of_pointer(
        &game,
        calculate_pointer_on_menu_choice(&places_menu_choices, CURRENT_MENU_CHOICE_CLICKED),
        CURRENT_CLICKED,
    );

    update(&mut game, &commands_of_the_click);

    const EXPECTED_QUIT_REQUESTED: bool = true;
    assert_eq!(
        game.quit_requested, EXPECTED_QUIT_REQUESTED,
        "that quit is requested after a click on quit game in the startup menu should be {EXPECTED_QUIT_REQUESTED}, it is {}",
        game.quit_requested
    );
}

#[test]
fn render_given_startup_menu_is_shown_when_start_game_is_clicked_then_game_scene_starts_after_collapse()
 {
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
        "the game of the test is set up with its window and its fonts"
    );

    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    let font_page = &game.render_configuration.font_page;
    let places_menu_choices = calculate_places_of_menu_choices(
        &game.render_configuration.menu_texts,
        &font_page.glyphs,
        font_page.line_height,
        game.render_configuration.projection_size,
        game.render_configuration.menu_title_y,
        game.render_configuration.menu_item_spacing,
    );
    if !try_measure_places_of_menu(&places_menu_choices) {
        return;
    }

    const CURRENT_MENU_CHOICE_CLICKED: MenuChoiceKind = MenuChoiceKind::StartGame;
    const CURRENT_CLICKED: bool = true;
    let commands_of_the_click = build_commands_of_pointer(
        &game,
        calculate_pointer_on_menu_choice(&places_menu_choices, CURRENT_MENU_CHOICE_CLICKED),
        CURRENT_CLICKED,
    );

    update(&mut game, &commands_of_the_click);
    run_update_with_commands(&mut game, &[], SCENE_STARTUP_COLLAPSE_TICKS.unsigned_abs());

    let in_the_game = read_world_state_of_game(&mut game.current_scene).is_some();

    const EXPECTED_IN_THE_GAME: bool = true;
    assert_eq!(
        in_the_game, EXPECTED_IN_THE_GAME,
        "that the game scene starts after a click on start game and the collapse should be {EXPECTED_IN_THE_GAME}, it is {in_the_game}"
    );
}

#[test]
fn render_given_startup_menu_is_shown_when_click_misses_start_game_then_startup_scene_stays_after_collapse_ticks()
 {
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
        "the game of the test is set up with its window and its fonts"
    );

    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    let font_page = &game.render_configuration.font_page;
    if !try_measure_places_of_menu(&calculate_places_of_menu_choices(
        &game.render_configuration.menu_texts,
        &font_page.glyphs,
        font_page.line_height,
        game.render_configuration.projection_size,
        game.render_configuration.menu_title_y,
        game.render_configuration.menu_item_spacing,
    )) {
        return;
    }

    let input_of_the_click = build_input_frame(&[]);

    update(&mut game, &input_of_the_click.commands);

    const CURRENT_TICKS_PAST_THE_COLLAPSE: i32 = SCENE_STARTUP_COLLAPSE_TICKS + 1;
    run_update_with_commands(
        &mut game,
        &[],
        CURRENT_TICKS_PAST_THE_COLLAPSE.unsigned_abs(),
    );

    let in_the_startup_scene = matches!(game.current_scene, Some(SceneKind::Startup(_)));

    const EXPECTED_IN_THE_STARTUP_SCENE: bool = true;
    assert_eq!(
        in_the_startup_scene, EXPECTED_IN_THE_STARTUP_SCENE,
        "that the startup scene stays after a click outside start game should be {EXPECTED_IN_THE_STARTUP_SCENE}, it is {in_the_startup_scene}"
    );
}

#[test]
fn render_given_startup_menu_is_shown_when_click_misses_start_game_then_no_collapse_starts() {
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
        "the game of the test is set up with its window and its fonts"
    );

    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    let font_page = &game.render_configuration.font_page;
    if !try_measure_places_of_menu(&calculate_places_of_menu_choices(
        &game.render_configuration.menu_texts,
        &font_page.glyphs,
        font_page.line_height,
        game.render_configuration.projection_size,
        game.render_configuration.menu_title_y,
        game.render_configuration.menu_item_spacing,
    )) {
        return;
    }

    let input_of_the_click = build_input_frame(&[]);

    update(&mut game, &input_of_the_click.commands);

    let scene_state = match &game.current_scene {
        Some(SceneKind::Startup(scene_state)) => Some(**scene_state),
        Some(SceneKind::Game(_)) | None => None,
    };
    assert!(
        scene_state.is_some(),
        "the world of the test stays in the startup scene"
    );
    let scene_state = scene_state.unwrap_or_default();

    const EXPECTED_COLLAPSE: CollapseKind = CollapseKind::None;
    assert_eq!(
        scene_state.collapse, EXPECTED_COLLAPSE,
        "the collapse after a click outside start game should be {EXPECTED_COLLAPSE:?}, it is {:?}",
        scene_state.collapse
    );
}

#[test]
fn render_given_start_game_is_marked_in_startup_menu_when_click_lands_outside_menu_items_then_startup_scene_state_stays_unchanged()
 {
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
        "the game of the test is set up with its window and its fonts"
    );

    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    let font_page = &game.render_configuration.font_page;
    let places_menu_choices = calculate_places_of_menu_choices(
        &game.render_configuration.menu_texts,
        &font_page.glyphs,
        font_page.line_height,
        game.render_configuration.projection_size,
        game.render_configuration.menu_title_y,
        game.render_configuration.menu_item_spacing,
    );
    if !try_measure_places_of_menu(&places_menu_choices) {
        return;
    }

    const CURRENT_POINTER_OUTSIDE_THE_MENU_ITEMS: IVec2 = IVec2::new(0, 0);
    const CURRENT_CLICKED: bool = true;
    let commands_of_the_click = build_commands_of_pointer(
        &game,
        CURRENT_POINTER_OUTSIDE_THE_MENU_ITEMS,
        CURRENT_CLICKED,
    );

    update(&mut game, &commands_of_the_click);

    let Some(scene_state) = read_scene_state_in_startup_scene(
        &mut game.current_scene,
        "the world is still in the startup scene after the click outside the menu items",
    ) else {
        return;
    };

    const EXPECTED_SCENE_STATE: SceneStartupState = SceneStartupState {
        menu_choice: SceneStartupMenuChoiceKind::StartGame,
        collapse_ticks: 0,
        collapse: CollapseKind::None,
        quit_requested: false,
    };
    assert_eq!(
        *scene_state, EXPECTED_SCENE_STATE,
        "the startup scene after a click outside the menu items should be {EXPECTED_SCENE_STATE:?}, it is {:?}",
        *scene_state
    );
}

#[test]
fn scene_given_last_menu_item_is_marked_when_down_key_is_pressed_then_first_menu_item_is_marked() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);

    let Some(scene_state_at_the_start) = read_scene_state_in_startup_scene(
        &mut game.current_scene,
        "the world of the test starts in the startup scene",
    ) else {
        return;
    };

    const CURRENT_MENU_CHOICE_LAST: SceneStartupMenuChoiceKind =
        SceneStartupMenuChoiceKind::QuitGame;
    scene_state_at_the_start.menu_choice = CURRENT_MENU_CHOICE_LAST;

    run_update_with_frames(&mut game, &[&[InputCommand::KeySelectDown]]);

    let Some(scene_state) = read_scene_state_in_startup_scene(
        &mut game.current_scene,
        "the world is still in the startup scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_MENU_CHOICE: SceneStartupMenuChoiceKind = SceneStartupMenuChoiceKind::StartGame;
    assert_eq!(
        scene_state.menu_choice, EXPECTED_MENU_CHOICE,
        "the marked menu item after the down key on the last item should be {EXPECTED_MENU_CHOICE:?}, it is {:?}",
        scene_state.menu_choice
    );
}

#[test]
fn scene_given_start_game_is_marked_when_down_key_is_pressed_then_quit_game_is_marked() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);

    let Some(scene_state_at_the_start) = read_scene_state_in_startup_scene(
        &mut game.current_scene,
        "the world of the test starts in the startup scene",
    ) else {
        return;
    };

    const CURRENT_MENU_CHOICE: SceneStartupMenuChoiceKind = SceneStartupMenuChoiceKind::StartGame;
    scene_state_at_the_start.menu_choice = CURRENT_MENU_CHOICE;

    run_update_with_frames(&mut game, &[&[InputCommand::KeySelectDown]]);

    let Some(scene_state) = read_scene_state_in_startup_scene(
        &mut game.current_scene,
        "the world is still in the startup scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_MENU_CHOICE: SceneStartupMenuChoiceKind = SceneStartupMenuChoiceKind::QuitGame;
    assert_eq!(
        scene_state.menu_choice, EXPECTED_MENU_CHOICE,
        "the marked menu item after the down key on start game should be {EXPECTED_MENU_CHOICE:?}, it is {:?}",
        scene_state.menu_choice
    );
}

#[test]
fn scene_given_start_game_is_marked_when_arrow_down_key_is_pressed_then_quit_game_is_marked() {
    const CURRENT_MENU_CHOICE: SceneStartupMenuChoiceKind = SceneStartupMenuChoiceKind::StartGame;
    const CURRENT_KEY: KeyCode = KeyCode::ArrowDown;
    let mut game = press_key_down_in_startup_menu(CURRENT_MENU_CHOICE, CURRENT_KEY);

    let Some(scene_state) = read_scene_state_in_startup_scene(
        &mut game.current_scene,
        "the world is still in the startup scene after the key",
    ) else {
        return;
    };

    const EXPECTED_MENU_CHOICE: SceneStartupMenuChoiceKind = SceneStartupMenuChoiceKind::QuitGame;
    assert_eq!(
        scene_state.menu_choice, EXPECTED_MENU_CHOICE,
        "the marked menu item after the arrow down key on start game should be {EXPECTED_MENU_CHOICE:?}, it is {:?}",
        scene_state.menu_choice
    );
}

#[test]
fn scene_given_start_game_is_marked_when_s_key_is_pressed_then_quit_game_is_marked() {
    const CURRENT_MENU_CHOICE: SceneStartupMenuChoiceKind = SceneStartupMenuChoiceKind::StartGame;
    const CURRENT_KEY: KeyCode = KeyCode::KeyS;
    let mut game = press_key_down_in_startup_menu(CURRENT_MENU_CHOICE, CURRENT_KEY);

    let Some(scene_state) = read_scene_state_in_startup_scene(
        &mut game.current_scene,
        "the world is still in the startup scene after the key",
    ) else {
        return;
    };

    const EXPECTED_MENU_CHOICE: SceneStartupMenuChoiceKind = SceneStartupMenuChoiceKind::QuitGame;
    assert_eq!(
        scene_state.menu_choice, EXPECTED_MENU_CHOICE,
        "the marked menu item after the s key on start game should be {EXPECTED_MENU_CHOICE:?}, it is {:?}",
        scene_state.menu_choice
    );
}

#[test]
fn render_given_start_game_is_marked_when_pointer_moves_over_quit_game_then_quit_game_is_marked() {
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
        "the game of the test is set up with its window and its fonts"
    );

    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    let font_page = &game.render_configuration.font_page;
    let places_menu_choices = calculate_places_of_menu_choices(
        &game.render_configuration.menu_texts,
        &font_page.glyphs,
        font_page.line_height,
        game.render_configuration.projection_size,
        game.render_configuration.menu_title_y,
        game.render_configuration.menu_item_spacing,
    );
    if !try_measure_places_of_menu(&places_menu_choices) {
        return;
    }

    let Some(scene_state_at_the_start) = read_scene_state_in_startup_scene(
        &mut game.current_scene,
        "the world of the test starts in the startup scene",
    ) else {
        return;
    };

    const CURRENT_MENU_CHOICE_MARKED: SceneStartupMenuChoiceKind =
        SceneStartupMenuChoiceKind::StartGame;
    scene_state_at_the_start.menu_choice = CURRENT_MENU_CHOICE_MARKED;

    const CURRENT_MENU_CHOICE_POINTED: MenuChoiceKind = MenuChoiceKind::QuitGame;
    const CURRENT_CLICKED: bool = false;
    let commands_of_the_pointer = build_commands_of_pointer(
        &game,
        calculate_pointer_on_menu_choice(&places_menu_choices, CURRENT_MENU_CHOICE_POINTED),
        CURRENT_CLICKED,
    );

    update(&mut game, &commands_of_the_pointer);

    let Some(scene_state) = read_scene_state_in_startup_scene(
        &mut game.current_scene,
        "the world is still in the startup scene after the pointer moved",
    ) else {
        return;
    };

    const EXPECTED_MENU_CHOICE: SceneStartupMenuChoiceKind = SceneStartupMenuChoiceKind::QuitGame;
    assert_eq!(
        scene_state.menu_choice, EXPECTED_MENU_CHOICE,
        "the marked menu item with the pointer over quit game should be {EXPECTED_MENU_CHOICE:?}, it is {:?}",
        scene_state.menu_choice
    );
}

#[test]
fn render_given_quit_game_is_marked_when_pointer_moves_over_start_game_then_start_game_is_marked() {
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
        "the game of the test is set up with its window and its fonts"
    );

    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    let font_page = &game.render_configuration.font_page;
    let places_menu_choices = calculate_places_of_menu_choices(
        &game.render_configuration.menu_texts,
        &font_page.glyphs,
        font_page.line_height,
        game.render_configuration.projection_size,
        game.render_configuration.menu_title_y,
        game.render_configuration.menu_item_spacing,
    );
    if !try_measure_places_of_menu(&places_menu_choices) {
        return;
    }

    let Some(scene_state_at_the_start) = read_scene_state_in_startup_scene(
        &mut game.current_scene,
        "the world of the test starts in the startup scene",
    ) else {
        return;
    };

    const CURRENT_MENU_CHOICE_MARKED: SceneStartupMenuChoiceKind =
        SceneStartupMenuChoiceKind::QuitGame;
    scene_state_at_the_start.menu_choice = CURRENT_MENU_CHOICE_MARKED;

    const CURRENT_MENU_CHOICE_POINTED: MenuChoiceKind = MenuChoiceKind::StartGame;
    const CURRENT_CLICKED: bool = false;
    let commands_of_the_pointer = build_commands_of_pointer(
        &game,
        calculate_pointer_on_menu_choice(&places_menu_choices, CURRENT_MENU_CHOICE_POINTED),
        CURRENT_CLICKED,
    );

    update(&mut game, &commands_of_the_pointer);

    let Some(scene_state) = read_scene_state_in_startup_scene(
        &mut game.current_scene,
        "the world is still in the startup scene after the pointer moved",
    ) else {
        return;
    };

    const EXPECTED_MENU_CHOICE: SceneStartupMenuChoiceKind = SceneStartupMenuChoiceKind::StartGame;
    assert_eq!(
        scene_state.menu_choice, EXPECTED_MENU_CHOICE,
        "the marked menu item with the pointer over start game should be {EXPECTED_MENU_CHOICE:?}, it is {:?}",
        scene_state.menu_choice
    );
}

#[test]
fn scene_given_startup_scene_is_collapsing_when_collapse_runs_until_one_tick_before_its_end_then_startup_scene_still_shows()
 {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);

    run_update_with_frames(&mut game, &[&[InputCommand::KeyChoose]]);

    const CURRENT_TICKS_OF_THE_COLLAPSE_BEFORE_THE_SWITCH: i32 = SCENE_STARTUP_COLLAPSE_TICKS - 1;
    run_update_with_commands(
        &mut game,
        &[],
        CURRENT_TICKS_OF_THE_COLLAPSE_BEFORE_THE_SWITCH.unsigned_abs(),
    );

    let in_the_startup_scene = matches!(game.current_scene, Some(SceneKind::Startup(_)));

    const EXPECTED_IN_THE_STARTUP_SCENE: bool = true;
    assert_eq!(
        in_the_startup_scene, EXPECTED_IN_THE_STARTUP_SCENE,
        "that the startup scene still shows one tick before the collapse ends should be {EXPECTED_IN_THE_STARTUP_SCENE}, it is {in_the_startup_scene}"
    );
}

#[test]
fn scene_given_first_menu_item_is_marked_when_up_key_is_pressed_then_last_menu_item_is_marked() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);

    let Some(scene_state_at_the_start) = read_scene_state_in_startup_scene(
        &mut game.current_scene,
        "the world of the test starts in the startup scene",
    ) else {
        return;
    };

    const CURRENT_MENU_CHOICE_FIRST: SceneStartupMenuChoiceKind =
        SceneStartupMenuChoiceKind::StartGame;
    scene_state_at_the_start.menu_choice = CURRENT_MENU_CHOICE_FIRST;

    run_update_with_frames(&mut game, &[&[InputCommand::KeySelectUp]]);

    let Some(scene_state) = read_scene_state_in_startup_scene(
        &mut game.current_scene,
        "the world is still in the startup scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_MENU_CHOICE: SceneStartupMenuChoiceKind = SceneStartupMenuChoiceKind::QuitGame;
    assert_eq!(
        scene_state.menu_choice, EXPECTED_MENU_CHOICE,
        "the marked menu item after the up key on the first item should be {EXPECTED_MENU_CHOICE:?}, it is {:?}",
        scene_state.menu_choice
    );
}

#[test]
fn scene_given_quit_game_is_marked_when_up_key_is_pressed_then_start_game_is_marked() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);

    let Some(scene_state_at_the_start) = read_scene_state_in_startup_scene(
        &mut game.current_scene,
        "the world of the test starts in the startup scene",
    ) else {
        return;
    };

    const CURRENT_MENU_CHOICE: SceneStartupMenuChoiceKind = SceneStartupMenuChoiceKind::QuitGame;
    scene_state_at_the_start.menu_choice = CURRENT_MENU_CHOICE;

    run_update_with_frames(&mut game, &[&[InputCommand::KeySelectUp]]);

    let Some(scene_state) = read_scene_state_in_startup_scene(
        &mut game.current_scene,
        "the world is still in the startup scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_MENU_CHOICE: SceneStartupMenuChoiceKind = SceneStartupMenuChoiceKind::StartGame;
    assert_eq!(
        scene_state.menu_choice, EXPECTED_MENU_CHOICE,
        "the marked menu item after the up key on quit game should be {EXPECTED_MENU_CHOICE:?}, it is {:?}",
        scene_state.menu_choice
    );
}

#[test]
fn scene_given_quit_game_is_marked_when_arrow_up_key_is_pressed_then_start_game_is_marked() {
    const CURRENT_MENU_CHOICE: SceneStartupMenuChoiceKind = SceneStartupMenuChoiceKind::QuitGame;
    const CURRENT_KEY: KeyCode = KeyCode::ArrowUp;
    let mut game = press_key_down_in_startup_menu(CURRENT_MENU_CHOICE, CURRENT_KEY);

    let Some(scene_state) = read_scene_state_in_startup_scene(
        &mut game.current_scene,
        "the world is still in the startup scene after the key",
    ) else {
        return;
    };

    const EXPECTED_MENU_CHOICE: SceneStartupMenuChoiceKind = SceneStartupMenuChoiceKind::StartGame;
    assert_eq!(
        scene_state.menu_choice, EXPECTED_MENU_CHOICE,
        "the marked menu item after the arrow up key on quit game should be {EXPECTED_MENU_CHOICE:?}, it is {:?}",
        scene_state.menu_choice
    );
}

#[test]
fn scene_given_quit_game_is_marked_when_w_key_is_pressed_then_start_game_is_marked() {
    const CURRENT_MENU_CHOICE: SceneStartupMenuChoiceKind = SceneStartupMenuChoiceKind::QuitGame;
    const CURRENT_KEY: KeyCode = KeyCode::KeyW;
    let mut game = press_key_down_in_startup_menu(CURRENT_MENU_CHOICE, CURRENT_KEY);

    let Some(scene_state) = read_scene_state_in_startup_scene(
        &mut game.current_scene,
        "the world is still in the startup scene after the key",
    ) else {
        return;
    };

    const EXPECTED_MENU_CHOICE: SceneStartupMenuChoiceKind = SceneStartupMenuChoiceKind::StartGame;
    assert_eq!(
        scene_state.menu_choice, EXPECTED_MENU_CHOICE,
        "the marked menu item after the w key on quit game should be {EXPECTED_MENU_CHOICE:?}, it is {:?}",
        scene_state.menu_choice
    );
}

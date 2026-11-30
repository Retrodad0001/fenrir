use fenrir_utils::graphics::{Gpu, SpriteInstance};
use fenrir_utils::math::METER;
use fenrir_utils::test_helpers::create_gpu_of_the_test;
use fenrir_utils::types::IRect;
use glam::{IVec2, Vec2};
use winit::keyboard::KeyCode;

use super::DebugInfo;
use super::{
    FrameStatistics, build_frame_of_debug_interface, process_command_of_debug_interface,
    process_command_of_debug_view, process_event_of_debug_interface, try_start_debug_interface,
};
use crate::atlas_generated::AtlasSpriteKind;
use crate::core_game_info::GameInfo;
use crate::core_graphics::PreviousTick;
use crate::core_input::{InputCommand, InputEvent, MouseButtonKind};
use crate::core_rendering::{
    GraphicsKind, calculate_places_of_menu_choices, describe_render_configuration,
};
use crate::core_scenes::SceneKind;
use crate::scene_game::start_a_new_game_from_first_level;
use crate::scene_startup::SCENE_STARTUP_COLLAPSE_TICKS;
use crate::test_helper::{
    TITLE_LOG_OF_THE_TESTS, calculate_pointer_on_menu_choice, count_sprites_of_atlas_sprite,
    is_rect_image_different_between_snapshots, read_scene_state_in_game_scene,
    read_snapshot_output, read_world_state_in_game_scene, run_update_with_commands,
    run_update_with_frames,
};
use crate::{MenuChoiceKind, draw, try_initialize};

#[must_use]
fn count_sprites_of_ball(
    sprites: &[SpriteInstance],
    sprites_bloomed: &[SpriteInstance],
    layer_size: IVec2,
) -> usize {
    let instance_lists_sprites: [&[SpriteInstance]; 2] = [sprites, sprites_bloomed];

    count_sprites_of_atlas_sprite(layer_size, &instance_lists_sprites, AtlasSpriteKind::Ball0)
}

/// The game of a test after an event reached the debug interface that F12 showed.
struct EventAtDebugInterfaceOfTest<'gpu> {
    /// The game of the test.
    game: GameInfo<'gpu>,
    /// Whether the debug interface took the event.
    event_taken: bool,
}

/// The game of a test after the up key reached the debug interface that F12 showed in the
/// game scene.
struct UpKeyAtDebugInterfaceOfTest<'gpu> {
    /// The game of the test and whether the debug interface took the up key.
    event_at_debug_interface: EventAtDebugInterfaceOfTest<'gpu>,
    /// The y of the player paddle before the up key.
    y_of_the_player_paddle_before_the_key: i32,
}

/// Sets the game of a test up on the GPU of the test and starts its debug interface, and
/// checks that both are.
#[must_use]
fn set_up_game_with_debug_interface_started_of_test(
    gpu_of_the_test: Option<&Gpu>,
) -> Option<GameInfo<'_>> {
    let mut game = GameInfo::new(describe_render_configuration());
    let game_initialized = gpu_of_the_test.is_some_and(|gpu| {
        try_initialize(
            &mut game,
            TITLE_LOG_OF_THE_TESTS,
            GraphicsKind::Headless(gpu),
        )
        .is_some()
    });
    assert!(game_initialized, "the game of the test is set up");
    let gpu = gpu_of_the_test?;

    game.debug_info = DebugInfo::new(
        try_start_debug_interface(game.render_configuration.window.as_deref(), Some(gpu)),
        true,
        false,
        false,
        FrameStatistics::default(),
        game.camera,
    );
    assert!(
        game.debug_info.ui_started,
        "the debug interface of the test is started"
    );

    Some(game)
}

/// Shows the debug interface of the game of a test with F12, and checks that it shows.
fn show_debug_interface_with_f12_of_test(game: &mut GameInfo<'_>) {
    process_command_of_debug_interface(
        &mut game.debug_enabled,
        &mut game.debug_info,
        InputCommand::RequestDebugOnOff,
    );
    assert!(
        game.debug_enabled,
        "the debug interface of the test is shown after F12"
    );
}

/// Sets the game of a test up in the startup scene with the debug interface shown after F12,
/// and sends the debug interface the choose key.
#[must_use]
fn press_choose_key_at_debug_interface_in_startup_scene_of_test(
    gpu_of_the_test: Option<&Gpu>,
) -> Option<EventAtDebugInterfaceOfTest<'_>> {
    let mut game = set_up_game_with_debug_interface_started_of_test(gpu_of_the_test)?;
    show_debug_interface_with_f12_of_test(&mut game);

    let event_choose = InputEvent::KeyDown {
        key: KeyCode::Enter,
        repeat: false,
    };
    let event_taken =
        process_event_of_debug_interface(&mut game.debug_info, game.debug_enabled, event_choose);

    Some(EventAtDebugInterfaceOfTest { game, event_taken })
}

/// Sets the game of a test up in the startup scene with the debug interface shown after F12
/// and the pointer over start game, and sends the debug interface a click of the left mouse
/// button.
#[must_use]
fn click_start_game_at_debug_interface_in_startup_scene_of_test(
    gpu_of_the_test: Option<&Gpu>,
) -> Option<EventAtDebugInterfaceOfTest<'_>> {
    let mut game = set_up_game_with_debug_interface_started_of_test(gpu_of_the_test)?;
    show_debug_interface_with_f12_of_test(&mut game);

    let font_page = &game.render_configuration.font_page;
    let places_menu_choices = calculate_places_of_menu_choices(
        &game.render_configuration.menu_texts,
        &font_page.glyphs,
        font_page.line_height,
        game.render_configuration.projection_size,
        game.render_configuration.menu_title_y,
        game.render_configuration.menu_item_spacing,
    );
    let pointer_on_start_game =
        calculate_pointer_on_menu_choice(&places_menu_choices, MenuChoiceKind::StartGame);
    let event_pointer = InputEvent::PointerMoved {
        position: pointer_on_start_game.as_vec2(),
    };
    let _pointer_taken =
        process_event_of_debug_interface(&mut game.debug_info, game.debug_enabled, event_pointer);
    let event_click = InputEvent::MouseButtonDown {
        button: MouseButtonKind::Left,
    };
    let event_taken =
        process_event_of_debug_interface(&mut game.debug_info, game.debug_enabled, event_click);

    Some(EventAtDebugInterfaceOfTest { game, event_taken })
}

/// Sets the game of a test up in the game scene of a new game from the first level with the
/// debug interface shown after F12, and sends the debug interface the up key.
#[must_use]
fn press_up_key_at_debug_interface_in_game_scene_of_test(
    gpu_of_the_test: Option<&Gpu>,
) -> Option<UpKeyAtDebugInterfaceOfTest<'_>> {
    let mut game = set_up_game_with_debug_interface_started_of_test(gpu_of_the_test)?;

    start_a_new_game_from_first_level(&mut game);
    let scene_state = read_scene_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test is in the game scene",
    )?;

    let y_of_the_player_paddle_before_the_key = scene_state.world_state.player_paddle.collider.y;

    show_debug_interface_with_f12_of_test(&mut game);
    let event_up = InputEvent::KeyDown {
        key: KeyCode::ArrowUp,
        repeat: false,
    };
    let event_taken =
        process_event_of_debug_interface(&mut game.debug_info, game.debug_enabled, event_up);

    Some(UpKeyAtDebugInterfaceOfTest {
        event_at_debug_interface: EventAtDebugInterfaceOfTest { game, event_taken },
        y_of_the_player_paddle_before_the_key,
    })
}

#[test]
fn render_given_debug_interface_is_shown_in_startup_scene_when_choose_key_is_pressed_then_debug_interface_does_not_take_choose_key()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    let Some(choose_key_at_debug_interface) =
        press_choose_key_at_debug_interface_in_startup_scene_of_test(gpu_of_the_test.as_ref())
    else {
        return;
    };

    let choose_key_taken = choose_key_at_debug_interface.event_taken;

    const EXPECTED_CHOOSE_KEY_TAKEN: bool = false;
    assert_eq!(
        choose_key_taken, EXPECTED_CHOOSE_KEY_TAKEN,
        "that the debug interface shown after F12 takes the choose key should be {EXPECTED_CHOOSE_KEY_TAKEN}, it is {choose_key_taken}"
    );
}

#[test]
fn render_given_debug_interface_is_shown_in_startup_scene_when_choose_key_is_pressed_then_game_scene_starts_after_collapse()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    let Some(EventAtDebugInterfaceOfTest { mut game, .. }) =
        press_choose_key_at_debug_interface_in_startup_scene_of_test(gpu_of_the_test.as_ref())
    else {
        return;
    };

    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    run_update_with_frames(&mut game, &[&[InputCommand::KeyChoose]]);
    run_update_with_commands(&mut game, &[], SCENE_STARTUP_COLLAPSE_TICKS.unsigned_abs());

    let in_the_game = matches!(game.current_scene, Some(SceneKind::Game(_)));

    const EXPECTED_IN_THE_GAME: bool = true;
    assert_eq!(
        in_the_game, EXPECTED_IN_THE_GAME,
        "that the game scene starts after the choose key with the debug interface shown and the collapse should be {EXPECTED_IN_THE_GAME}, it is {in_the_game}"
    );
}

#[test]
fn render_given_debug_interface_is_shown_in_startup_scene_when_start_game_is_clicked_then_debug_interface_takes_click()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    let Some(click_at_debug_interface) =
        click_start_game_at_debug_interface_in_startup_scene_of_test(gpu_of_the_test.as_ref())
    else {
        return;
    };

    let click_taken = click_at_debug_interface.event_taken;

    const EXPECTED_CLICK_TAKEN: bool = true;
    assert_eq!(
        click_taken, EXPECTED_CLICK_TAKEN,
        "that the debug interface shown after F12 takes the click on start game should be {EXPECTED_CLICK_TAKEN}, it is {click_taken}"
    );
}

#[test]
fn render_given_debug_interface_is_shown_in_startup_scene_when_start_game_is_clicked_then_startup_scene_still_shows_after_collapse_ticks()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    let Some(EventAtDebugInterfaceOfTest { mut game, .. }) =
        click_start_game_at_debug_interface_in_startup_scene_of_test(gpu_of_the_test.as_ref())
    else {
        return;
    };

    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    run_update_with_commands(
        &mut game,
        &[],
        SCENE_STARTUP_COLLAPSE_TICKS.unsigned_abs() + 1,
    );

    let in_the_startup = matches!(game.current_scene, Some(SceneKind::Startup(_)));

    const EXPECTED_IN_THE_STARTUP: bool = true;
    assert_eq!(
        in_the_startup, EXPECTED_IN_THE_STARTUP,
        "that the startup scene still shows after a click on start game with the debug interface shown should be {EXPECTED_IN_THE_STARTUP}, it is {in_the_startup}"
    );
}

#[test]
fn render_given_debug_interface_is_shown_in_game_scene_when_up_key_is_pressed_then_debug_interface_does_not_take_up_key()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    let Some(up_key_at_debug_interface) =
        press_up_key_at_debug_interface_in_game_scene_of_test(gpu_of_the_test.as_ref())
    else {
        return;
    };

    let up_key_taken = up_key_at_debug_interface
        .event_at_debug_interface
        .event_taken;

    const EXPECTED_UP_KEY_TAKEN: bool = false;
    assert_eq!(
        up_key_taken, EXPECTED_UP_KEY_TAKEN,
        "that the debug interface shown after F12 takes the up key should be {EXPECTED_UP_KEY_TAKEN}, it is {up_key_taken}"
    );
}

#[test]
fn render_given_debug_interface_is_shown_in_game_scene_when_up_key_is_held_then_player_paddle_moves_up()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    let Some(UpKeyAtDebugInterfaceOfTest {
        event_at_debug_interface: EventAtDebugInterfaceOfTest { mut game, .. },
        y_of_the_player_paddle_before_the_key,
    }) = press_up_key_at_debug_interface_in_game_scene_of_test(gpu_of_the_test.as_ref())
    else {
        return;
    };

    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    run_update_with_frames(&mut game, &[&[InputCommand::KeyMoveUp]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the up key",
    ) else {
        return;
    };

    let y_of_the_paddle_after_the_key = world_state.player_paddle.collider.y;
    let paddle_moved_up = y_of_the_paddle_after_the_key < y_of_the_player_paddle_before_the_key;

    const EXPECTED_PADDLE_MOVED_UP: bool = true;
    assert_eq!(
        paddle_moved_up, EXPECTED_PADDLE_MOVED_UP,
        "that the player paddle moves up from {y_of_the_player_paddle_before_the_key} with the debug interface shown should be {EXPECTED_PADDLE_MOVED_UP}, it is {paddle_moved_up} at {y_of_the_paddle_after_the_key}"
    );
}

#[test]
#[expect(clippy::too_many_lines, reason = "same steps as the Odin test")]
fn render_given_ball_is_right_of_view_of_debug_camera_when_debug_camera_zooms_out_then_ball_sprite_is_recorded()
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
    assert!(game_initialized, "the game of the test is set up");
    let Some(gpu) = gpu_of_the_test.as_ref() else {
        return;
    };

    game.debug_info = DebugInfo::new(
        try_start_debug_interface(game.render_configuration.window.as_deref(), Some(gpu)),
        false,
        false,
        false,
        FrameStatistics::default(),
        game.camera,
    );
    assert!(
        game.debug_info.ui_started,
        "the debug interface of the test is started"
    );

    start_a_new_game_from_first_level(&mut game);
    let Some(scene_state) = read_scene_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test is in the game scene",
    ) else {
        return;
    };

    const CURRENT_BALL_RIGHT_OF_THE_VIEW: IVec2 = IVec2::new(25 * METER, 9 * METER);
    scene_state.world_state.ball.collider.center = CURRENT_BALL_RIGHT_OF_THE_VIEW;

    process_command_of_debug_interface(
        &mut game.debug_enabled,
        &mut game.debug_info,
        InputCommand::RequestDebugOnOff,
    );

    let projection_size = game.render_configuration.projection_size;
    let camera_of_the_game = game.camera;
    let camera_before_the_zoom =
        build_frame_of_debug_interface(&mut game, camera_of_the_game, projection_size);

    const CURRENT_SECONDS: f32 = 0.0;
    draw(
        &mut game.renderer,
        camera_before_the_zoom,
        game.current_scene.as_ref(),
        game.level,
        game.wins,
        game.settings.wins_per_level,
        game.status,
        &game.render_configuration,
        &game.render_configuration.font_page.glyphs,
        CURRENT_SECONDS,
        PreviousTick::default(),
        1.0,
        &mut game.debug_info,
    );
    let layer_size = game
        .renderer
        .atlases
        .as_ref()
        .map_or(IVec2::ZERO, |atlases| atlases.layer_size);
    let count_sprites_before_the_zoom = count_sprites_of_ball(
        &game.renderer.world.sprites,
        &game.renderer.world.sprites_bloomed,
        layer_size,
    );

    const EXPECTED_SPRITES_BEFORE_THE_ZOOM: usize = 0;
    assert_eq!(
        count_sprites_before_the_zoom, EXPECTED_SPRITES_BEFORE_THE_ZOOM,
        "the sprites the ball outside the view records under the debug camera before the zoom should be {EXPECTED_SPRITES_BEFORE_THE_ZOOM}, it records {count_sprites_before_the_zoom}"
    );

    const CURRENT_WHEEL_NOTCHES_OUT: f32 = -4.0;
    process_command_of_debug_view(
        &mut game.debug_info,
        InputCommand::DebugMouseZoomOut,
        CURRENT_WHEEL_NOTCHES_OUT,
        Vec2::new(0.0, 0.0),
        game.render_configuration.projection_size.as_vec2() / 2.0,
    );
    let projection_size_after = game.render_configuration.projection_size;
    let camera_of_the_game_after = game.camera;
    let camera_after_the_zoom =
        build_frame_of_debug_interface(&mut game, camera_of_the_game_after, projection_size_after);
    draw(
        &mut game.renderer,
        camera_after_the_zoom,
        game.current_scene.as_ref(),
        game.level,
        game.wins,
        game.settings.wins_per_level,
        game.status,
        &game.render_configuration,
        &game.render_configuration.font_page.glyphs,
        CURRENT_SECONDS,
        PreviousTick::default(),
        1.0,
        &mut game.debug_info,
    );
    let count_sprites_after_the_zoom = count_sprites_of_ball(
        &game.renderer.world.sprites,
        &game.renderer.world.sprites_bloomed,
        layer_size,
    );

    const EXPECTED_SPRITES_AFTER_THE_ZOOM: usize = 1;
    assert_eq!(
        count_sprites_after_the_zoom, EXPECTED_SPRITES_AFTER_THE_ZOOM,
        "the sprites the ball records after the debug camera zoomed out over it should be {EXPECTED_SPRITES_AFTER_THE_ZOOM}, it recorded {count_sprites_after_the_zoom}"
    );
}

#[test]
fn render_given_world_is_in_game_scene_when_f12_is_pressed_then_debug_interface_is_shown() {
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
    assert!(game_initialized, "the game of the test is set up");
    let Some(gpu) = gpu_of_the_test.as_ref() else {
        return;
    };

    game.debug_info = DebugInfo::new(
        try_start_debug_interface(game.render_configuration.window.as_deref(), Some(gpu)),
        true,
        false,
        false,
        FrameStatistics::default(),
        game.camera,
    );
    assert!(
        game.debug_info.ui_started,
        "the debug interface of the test is started"
    );

    start_a_new_game_from_first_level(&mut game);
    assert!(
        matches!(game.current_scene, Some(SceneKind::Game(_))),
        "the world of the test is in the game scene"
    );

    process_command_of_debug_interface(
        &mut game.debug_enabled,
        &mut game.debug_info,
        InputCommand::RequestDebugOnOff,
    );

    let debug_interface_shown = game.debug_enabled;

    const EXPECTED_DEBUG_INTERFACE_SHOWN: bool = true;
    assert_eq!(
        debug_interface_shown, EXPECTED_DEBUG_INTERFACE_SHOWN,
        "that F12 shows the debug interface in the game scene should be {EXPECTED_DEBUG_INTERFACE_SHOWN}, it is {debug_interface_shown}"
    );
}

#[test]
fn render_given_world_is_in_startup_scene_when_f12_is_pressed_then_debug_interface_is_shown() {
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
    assert!(game_initialized, "the game of the test is set up");
    let Some(gpu) = gpu_of_the_test.as_ref() else {
        return;
    };

    game.debug_info = DebugInfo::new(
        try_start_debug_interface(game.render_configuration.window.as_deref(), Some(gpu)),
        true,
        false,
        false,
        FrameStatistics::default(),
        game.camera,
    );
    assert!(
        game.debug_info.ui_started,
        "the debug interface of the test is started"
    );

    assert!(
        matches!(game.current_scene, Some(SceneKind::Startup(_))),
        "the world of the test is in the startup scene"
    );

    process_command_of_debug_interface(
        &mut game.debug_enabled,
        &mut game.debug_info,
        InputCommand::RequestDebugOnOff,
    );

    let debug_interface_shown = game.debug_enabled;

    const EXPECTED_DEBUG_INTERFACE_SHOWN: bool = true;
    assert_eq!(
        debug_interface_shown, EXPECTED_DEBUG_INTERFACE_SHOWN,
        "that F12 shows the debug interface in the startup scene should be {EXPECTED_DEBUG_INTERFACE_SHOWN}, it is {debug_interface_shown}"
    );
}

#[test]
#[expect(clippy::too_many_lines, reason = "same steps as the Odin test")]
fn render_given_world_is_in_game_scene_when_f12_is_pressed_then_debug_interface_reaches_pixels_of_output()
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
    assert!(game_initialized, "the game of the test is set up");
    let Some(gpu) = gpu_of_the_test.as_ref() else {
        return;
    };

    game.debug_info = DebugInfo::new(
        try_start_debug_interface(game.render_configuration.window.as_deref(), Some(gpu)),
        false,
        false,
        false,
        FrameStatistics::default(),
        game.camera,
    );
    assert!(
        game.debug_info.ui_started,
        "the debug interface of the test is started"
    );

    start_a_new_game_from_first_level(&mut game);
    assert!(
        matches!(game.current_scene, Some(SceneKind::Game(_))),
        "the world of the test is in the game scene"
    );

    let projection_size = game.render_configuration.projection_size;
    let camera_of_the_game = game.camera;
    let camera_without_the_interface =
        build_frame_of_debug_interface(&mut game, camera_of_the_game, projection_size);

    const CURRENT_SECONDS: f32 = 0.0;
    draw(
        &mut game.renderer,
        camera_without_the_interface,
        game.current_scene.as_ref(),
        game.level,
        game.wins,
        game.settings.wins_per_level,
        game.status,
        &game.render_configuration,
        &game.render_configuration.font_page.glyphs,
        CURRENT_SECONDS,
        PreviousTick::default(),
        1.0,
        &mut game.debug_info,
    );
    let snapshot_without_interface = read_snapshot_output(
        gpu,
        game.renderer.output_texture.as_ref(),
        game.renderer.frame_size,
    );

    process_command_of_debug_interface(
        &mut game.debug_enabled,
        &mut game.debug_info,
        InputCommand::RequestDebugOnOff,
    );

    const CURRENT_FRAMES_UNTIL_DEBUG_INTERFACE_SHOWS: u32 = 2;
    for _ in 0..CURRENT_FRAMES_UNTIL_DEBUG_INTERFACE_SHOWS {
        let projection_size = game.render_configuration.projection_size;
        let camera_of_the_game = game.camera;
        let camera_with_the_interface =
            build_frame_of_debug_interface(&mut game, camera_of_the_game, projection_size);
        draw(
            &mut game.renderer,
            camera_with_the_interface,
            game.current_scene.as_ref(),
            game.level,
            game.wins,
            game.settings.wins_per_level,
            game.status,
            &game.render_configuration,
            &game.render_configuration.font_page.glyphs,
            CURRENT_SECONDS,
            PreviousTick::default(),
            1.0,
            &mut game.debug_info,
        );
    }

    let snapshot_with_interface = read_snapshot_output(
        gpu,
        game.renderer.output_texture.as_ref(),
        game.renderer.frame_size,
    );
    assert!(
        snapshot_without_interface.is_some() && snapshot_with_interface.is_some(),
        "the output texture is read back without and with the debug interface"
    );
    let snapshot_without_interface = snapshot_without_interface.unwrap_or_default();
    let snapshot_with_interface = snapshot_with_interface.unwrap_or_default();

    let interface_reached_pixels = is_rect_image_different_between_snapshots(
        &snapshot_with_interface,
        &snapshot_without_interface,
        IRect::new(
            0,
            0,
            snapshot_with_interface.size.x,
            snapshot_with_interface.size.y,
        ),
    );

    const EXPECTED_INTERFACE_REACHED_PIXELS: bool = true;
    assert_eq!(
        interface_reached_pixels, EXPECTED_INTERFACE_REACHED_PIXELS,
        "that the debug interface of the game scene reached the pixels should be {EXPECTED_INTERFACE_REACHED_PIXELS}, it is {interface_reached_pixels}"
    );
}

#[test]
#[expect(clippy::too_many_lines, reason = "same steps as the Odin test")]
fn render_given_world_is_in_startup_scene_when_f12_is_pressed_then_debug_interface_reaches_pixels_of_output()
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
    assert!(game_initialized, "the game of the test is set up");
    let Some(gpu) = gpu_of_the_test.as_ref() else {
        return;
    };

    game.debug_info = DebugInfo::new(
        try_start_debug_interface(game.render_configuration.window.as_deref(), Some(gpu)),
        true,
        false,
        false,
        FrameStatistics::default(),
        game.camera,
    );
    assert!(
        game.debug_info.ui_started,
        "the debug interface of the test is started"
    );

    let projection_size = game.render_configuration.projection_size;
    let camera_of_the_game = game.camera;
    let camera_without_the_interface =
        build_frame_of_debug_interface(&mut game, camera_of_the_game, projection_size);

    const CURRENT_SECONDS: f32 = 0.0;
    draw(
        &mut game.renderer,
        camera_without_the_interface,
        game.current_scene.as_ref(),
        game.level,
        game.wins,
        game.settings.wins_per_level,
        game.status,
        &game.render_configuration,
        &game.render_configuration.font_page.glyphs,
        CURRENT_SECONDS,
        PreviousTick::default(),
        1.0,
        &mut game.debug_info,
    );
    let snapshot_without_interface = read_snapshot_output(
        gpu,
        game.renderer.output_texture.as_ref(),
        game.renderer.frame_size,
    );

    process_command_of_debug_interface(
        &mut game.debug_enabled,
        &mut game.debug_info,
        InputCommand::RequestDebugOnOff,
    );

    const CURRENT_FRAMES_UNTIL_DEBUG_INTERFACE_SHOWS: u32 = 2;
    for _ in 0..CURRENT_FRAMES_UNTIL_DEBUG_INTERFACE_SHOWS {
        let projection_size = game.render_configuration.projection_size;
        let camera_of_the_game = game.camera;
        let camera_with_the_interface =
            build_frame_of_debug_interface(&mut game, camera_of_the_game, projection_size);
        draw(
            &mut game.renderer,
            camera_with_the_interface,
            game.current_scene.as_ref(),
            game.level,
            game.wins,
            game.settings.wins_per_level,
            game.status,
            &game.render_configuration,
            &game.render_configuration.font_page.glyphs,
            CURRENT_SECONDS,
            PreviousTick::default(),
            1.0,
            &mut game.debug_info,
        );
    }

    let snapshot_with_interface = read_snapshot_output(
        gpu,
        game.renderer.output_texture.as_ref(),
        game.renderer.frame_size,
    );
    assert!(
        snapshot_without_interface.is_some() && snapshot_with_interface.is_some(),
        "the output texture is read back without and with the debug interface"
    );
    let snapshot_without_interface = snapshot_without_interface.unwrap_or_default();
    let snapshot_with_interface = snapshot_with_interface.unwrap_or_default();

    let interface_reached_pixels = is_rect_image_different_between_snapshots(
        &snapshot_with_interface,
        &snapshot_without_interface,
        IRect::new(
            0,
            0,
            snapshot_with_interface.size.x,
            snapshot_with_interface.size.y,
        ),
    );

    const EXPECTED_INTERFACE_REACHED_PIXELS: bool = true;
    assert_eq!(
        interface_reached_pixels, EXPECTED_INTERFACE_REACHED_PIXELS,
        "that the debug interface of the startup scene reached the pixels should be {EXPECTED_INTERFACE_REACHED_PIXELS}, it is {interface_reached_pixels}"
    );
}

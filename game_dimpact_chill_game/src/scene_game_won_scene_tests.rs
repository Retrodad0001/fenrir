use fenrir_utils::types::Camera2D;
use glam::IVec2;

use crate::core_game_info::GameInfo;
use crate::core_game_settings::SETTINGS_AT_START;
use crate::scenes::switch_world_to_scene_of_game_won;
use crate::setup_game;
use crate::test_helper::{press_f12_twice_in_scene, run_a_frame_with_debug_interface};
use crate::view::CAMERA_ZOOM_AT_THE_START;

#[test]
fn scene_given_debug_interface_is_shown_in_game_won_scene_when_f12_is_pressed_then_debug_interface_is_hidden()
 {
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_game_won(&mut game.current_scene);

    if !press_f12_twice_in_scene(&mut game, "GAME_WON") {
        return;
    }

    const EXPECTED_THE_INTERFACE_IS_SHOWN: bool = false;
    assert_eq!(
        game.debug_enabled, EXPECTED_THE_INTERFACE_IS_SHOWN,
        "that the debug interface of the GAME_WON scene shows after a second F12 should be {EXPECTED_THE_INTERFACE_IS_SHOWN}, it is {}",
        game.debug_enabled
    );
}

#[test]
fn scene_given_game_won_scene_without_debug_interface_when_f12_is_pressed_then_debug_interface_is_shown()
 {
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_game_won(&mut game.current_scene);
    assert!(
        !game.debug_enabled,
        "the debug interface of the GAME_WON scene is hidden before F12"
    );

    const CURRENT_F12_PRESSED: bool = true;
    run_a_frame_with_debug_interface(&mut game, CURRENT_F12_PRESSED, 0, IVec2::new(0, 0));

    const EXPECTED_THE_INTERFACE_IS_SHOWN: bool = true;
    assert_eq!(
        game.debug_enabled, EXPECTED_THE_INTERFACE_IS_SHOWN,
        "that F12 shows the debug interface in the GAME_WON scene should be {EXPECTED_THE_INTERFACE_IS_SHOWN}, it is {}",
        game.debug_enabled
    );
}

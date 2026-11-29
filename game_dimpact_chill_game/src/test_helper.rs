//! The helpers the tests of dimpact chill game share: the ticks of a move, the frames of commands
//! and of the debug interface, and the checks of the pixels of a snapshot.

use fenrir_utils::math::{
    METER, NO_POINTER, calculate_cell_under_collider, calculate_distance_per_tick,
    convert_irect_to_frect,
};
use fenrir_utils::test_helpers::{
    Snapshot, calculate_rect_in_image_by_rect_projection,
    is_any_pixel_rect_different_from_background_by_difference,
};
use fenrir_utils::types::{Camera2D, FRect, IRect};
use glam::IVec2;

use crate::core_entities::{Enemy, EnemyKind, EnemyStateKind};
use crate::core_game_info::GameInfo;
use crate::core_game_settings::{GameSettings, SETTINGS_AT_START};
use crate::core_graphics::{FontDescription, create_render_configuration_of_dimpact_chill_game};
use crate::core_input::{Input, InputCommand};
use crate::core_rendering::{FONT_COUNT, PIXELS_PER_METER};
use crate::core_scenes::SceneKind;
use crate::render_test_helpers::calculate_place_on_screen;
use crate::scene_game::{SceneGameSimulationState, calculate_collider_of_size_in_cell};
use crate::scenes::read_world_state_of_game;
use crate::world_constants::TILE_SIZE;
use crate::{apply_debug_on_off_request, update, update_controls_frame};

/// How much a channel of a pixel differs at least to count as a different pixel.
pub(crate) const CURRENT_DIFFERENCE_AT_LEAST: i32 = 8;

/// Returns the ticks an enemy takes to walk one cell at the speed of the start.
#[must_use]
pub(crate) fn calculate_ticks_of_one_cell_of_enemy() -> usize {
    let distance_per_tick =
        calculate_distance_per_tick(SETTINGS_AT_START.enemy_max_speed_meters_per_second);

    usize::try_from((TILE_SIZE + distance_per_tick - 1) / distance_per_tick).unwrap_or(0)
}

/// Returns the ticks the player takes to walk one cell at the speed of the start.
#[must_use]
pub(crate) fn calculate_ticks_of_one_cell_of_player() -> usize {
    let distance_per_tick =
        calculate_distance_per_tick(SETTINGS_AT_START.player_max_speed_meters_per_second);

    usize::try_from((TILE_SIZE + distance_per_tick - 1) / distance_per_tick).unwrap_or(0)
}

/// Returns the ticks the player takes to walk down out of the blast of a bomb it dropped.
#[must_use]
pub(crate) fn calculate_ticks_walking_down_out_of_blast() -> usize {
    let cells_out_of_the_blast = usize::try_from(SETTINGS_AT_START.blast_tiles + 1).unwrap_or(0);

    cells_out_of_the_blast * calculate_ticks_of_one_cell_of_player()
}

/// Drops a bomb where the player stands and walks the player down out of its blast.
///
/// Returns the cell of the bomb and the ticks since the drop, or no cell and no ticks outside the
/// game scene.
#[must_use]
pub(crate) fn drop_a_bomb_and_walk_down_out_of_its_blast(
    game: &mut GameInfo<'_>,
) -> (IVec2, usize) {
    let Some(world_state_game) = read_world_state_of_game(game.current_scene.as_ref()) else {
        return (IVec2::ZERO, 0);
    };

    let cell_of_the_bomb =
        calculate_cell_under_collider(world_state_game.player.collider, TILE_SIZE);

    const CURRENT_TICKS_DROPPING_THE_BOMB: usize = 1;
    run_frames_with_commands(
        game,
        &[InputCommand::KeyDropBomb],
        CURRENT_TICKS_DROPPING_THE_BOMB,
    );
    let ticks_walking_down_out_of_the_blast = calculate_ticks_walking_down_out_of_blast();
    run_frames_with_commands(
        game,
        &[InputCommand::KeyMoveDown],
        ticks_walking_down_out_of_the_blast,
    );

    let ticks_since_the_drop =
        CURRENT_TICKS_DROPPING_THE_BOMB + ticks_walking_down_out_of_the_blast;

    (cell_of_the_bomb, ticks_since_the_drop)
}

/// Returns whether a collider of the world reached the pixels of a snapshot under a camera.
#[must_use]
pub(crate) fn is_collider_on_snapshot(
    snapshot: &Snapshot,
    collider: IRect,
    background: [u8; 4],
    projection_size: IVec2,
    camera: Camera2D,
) -> bool {
    is_instance_on_snapshot(
        snapshot,
        convert_irect_to_frect(collider, METER / PIXELS_PER_METER),
        background,
        projection_size,
        camera,
    )
}

/// Returns whether an enemy stands on the last cell of its path.
#[must_use]
pub(crate) fn is_enemy_on_last_cell_of_its_path(
    scene_kind: Option<&SceneKind>,
    enemy_index: usize,
) -> bool {
    let Some(world_state_game) = read_world_state_of_game(scene_kind) else {
        return false;
    };

    let Some(path_length) = world_state_game
        .enemies
        .get(enemy_index)
        .map(|enemy| enemy.path_length)
    else {
        return false;
    };
    if path_length == 0 {
        return false;
    }

    let Some(collider_of_the_enemy) = world_state_game
        .enemies
        .get(enemy_index)
        .map(|enemy| &enemy.collider)
    else {
        return false;
    };
    let cell_of_the_enemy = calculate_cell_under_collider(*collider_of_the_enemy, TILE_SIZE);

    world_state_game
        .enemies
        .get(enemy_index)
        .map(|enemy| &enemy.path)
        .and_then(|path| path.get(path_length - 1))
        .is_some_and(|last_cell| *last_cell == cell_of_the_enemy)
}

/// Returns whether a rectangle of the world reached the pixels of a snapshot under a camera.
#[must_use]
pub(crate) fn is_instance_on_snapshot(
    snapshot: &Snapshot,
    frect_world: FRect,
    background: [u8; 4],
    projection_size: IVec2,
    camera: Camera2D,
) -> bool {
    let irect_image = calculate_rect_in_image_by_rect_projection(
        calculate_place_on_screen(frect_world, camera),
        snapshot.size,
        projection_size,
    );

    is_any_pixel_rect_different_from_background_by_difference(
        &snapshot.pixels,
        snapshot.size,
        irect_image,
        background,
        CURRENT_DIFFERENCE_AT_LEAST,
    )
}

/// Presses F12 in two frames of a scene: the first shows the debug interface, the second hides
/// it again.
///
/// Returns whether the first F12 showed the debug interface, which the test checks.
#[must_use]
pub(crate) fn press_f12_twice_in_scene(game: &mut GameInfo<'_>, scene_kind_name: &str) -> bool {
    run_a_frame_with_debug_interface(game, true, 0, IVec2::new(0, 0));
    assert!(
        game.debug_enabled,
        "the first F12 should show the debug interface in the {scene_kind_name} scene, it shows {}",
        game.debug_enabled
    );
    if !game.debug_enabled {
        return false;
    }

    run_a_frame_with_debug_interface(game, true, 0, IVec2::new(0, 0));

    true
}

/// Puts an enemy of a kind that is moving on a cell into the next free slot of the enemies of a
/// world, with a path whose first cell is the cell of its next step and a path step of 0.
///
/// Returns the index of the enemy, or `None` when the enemies of the world are full.
#[must_use]
pub(crate) fn put_a_moving_enemy_with_a_path_in_cell(
    world_state_game: &mut SceneGameSimulationState,
    enemy_kind: EnemyKind,
    cell_of_the_enemy: IVec2,
    path_of_the_enemy: &[IVec2],
    game_settings: GameSettings,
) -> Option<usize> {
    let collider_of_the_enemy =
        calculate_collider_of_size_in_cell(cell_of_the_enemy, game_settings.enemy_size, TILE_SIZE);

    const CURRENT_PATH_STEP: usize = 0;
    const CURRENT_STATE_TICK: i32 = 0;
    let enemy = Enemy::new(
        enemy_kind,
        collider_of_the_enemy,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Moving,
        CURRENT_STATE_TICK,
        CURRENT_PATH_STEP,
        cell_of_the_enemy,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_hits_to_die,
        game_settings.necromancer_spawn_ticks,
    );
    let index_of_the_enemy = world_state_game.enemy_count;
    *world_state_game.enemies.get_mut(index_of_the_enemy)? = enemy;

    if let Some(path) = world_state_game
        .enemies
        .get_mut(index_of_the_enemy)
        .map(|enemy| &mut enemy.path)
    {
        for (cell_of_the_path, cell) in path.iter_mut().zip(path_of_the_enemy) {
            *cell_of_the_path = *cell;
        }
    }

    if let Some(enemy) = world_state_game.enemies.get_mut(index_of_the_enemy) {
        enemy.path_length = path_of_the_enemy.len();
    }
    world_state_game.enemy_count += 1;
    world_state_game.enemies_alive = i32::try_from(world_state_game.enemy_count).unwrap_or(0);

    Some(index_of_the_enemy)
}

/// Runs a frame and a tick with the debug interface started: an F12, the turns of the wheel and
/// a drag of the mouse run the controls of the frame, the debug switch and the tick.
pub(crate) fn run_a_frame_with_debug_interface(
    game: &mut GameInfo<'_>,
    f12_pressed: bool,
    wheel_notches: i32,
    drag: IVec2,
) {
    game.debug_info.ui_started = true;

    let mut render_configuration =
        create_render_configuration_of_dimpact_chill_game([FontDescription::default(); FONT_COUNT]);
    let mut frame_input = Input::new();
    if f12_pressed {
        frame_input
            .commands
            .push_back(InputCommand::RequestDebugOnOff);
    }

    for _ in 0..wheel_notches {
        frame_input
            .commands
            .push_back(InputCommand::DebugMouseZoomIn);
    }

    if drag != IVec2::new(0, 0) {
        frame_input.commands.push_back(InputCommand::DebugMouseDrag);
    }

    update_controls_frame(
        game.debug_enabled,
        &mut game.debug_info,
        game.current_scene.as_ref(),
        render_configuration.screen_look.game.hud_height,
        render_configuration.projection_size,
        game.window_pixel_size,
        render_configuration.font_page_format,
        render_configuration.font_page_width,
        render_configuration.font_page_padding,
        render_configuration.font_page_leading,
        None,
        render_configuration.atlas_surface.as_ref(),
        &render_configuration.logos,
        &mut render_configuration.fonts,
        &game.asset_pack,
        &mut game.renderer.atlases,
        NO_POINTER,
        drag,
        &frame_input,
    );
    apply_debug_on_off_request(
        &mut game.debug_enabled,
        &mut game.debug_info,
        game.camera,
        game.current_scene.as_ref(),
        &frame_input.commands,
    );
    update(
        game,
        render_configuration.screen_look.game.hud_height,
        render_configuration.projection_size,
        &frame_input.commands,
    );

    game.debug_info.ui_started = false;
}

/// Runs ticks of the game, each with the same commands.
pub(crate) fn run_frames_with_commands(
    game: &mut GameInfo<'_>,
    commands: &[InputCommand],
    total_times_process_should_run: usize,
) {
    let render_configuration =
        create_render_configuration_of_dimpact_chill_game([FontDescription::default(); FONT_COUNT]);
    for _ in 0..total_times_process_should_run {
        let mut frame_input = Input::new();
        frame_input.commands.extend(commands.iter().copied());

        update(
            game,
            render_configuration.screen_look.game.hud_height,
            render_configuration.projection_size,
            &frame_input.commands,
        );
    }
}

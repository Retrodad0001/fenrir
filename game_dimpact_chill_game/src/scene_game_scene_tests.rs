use super::{
    BLAST_ARM_COUNT, BOMB_MAX, ENEMY_MAX, LEVEL_GROWTH_CELLS, LEVEL_SIZE_AT_THE_START, LIVES_MAX,
    START_CELL_OF_THE_PLAYER, SceneGameSimulationState, calculate_cell_of_arm,
    calculate_collider_of_size_in_cell, calculate_count_and_free_slot_of_lit_bombs,
    calculate_size_of_level, is_cell_a_pillar, put_a_destructible_wall_in_cell,
    try_set_up_a_new_game, write_at,
};
use crate::core_entities::{
    Bomb, Door, Enemy, EnemyKind, EnemyStateKind, Pickup, PickupKind, Wall, create_enemy_in_cell,
    create_player_in_cell, read_of_enemy_kind,
};
use crate::core_game_info::{GameInfo, LevelOutcomeKind, PauseKind};
use crate::core_game_settings::{GameSettings, SETTINGS_AT_START};
use crate::core_graphics::{FontDescription, create_render_configuration_of_dimpact_chill_game};
use crate::core_input::InputCommand;
use crate::core_rendering::{FONT_COUNT, PIXELS_PER_METER};
use crate::scene_game::is_collider_on_place_in_cell;
use crate::scenes::{read_world_state_of_game, read_world_state_of_game_mut};
use crate::test_helper::{
    calculate_ticks_of_one_cell_of_enemy, calculate_ticks_of_one_cell_of_player,
    drop_a_bomb_and_walk_down_out_of_its_blast, is_enemy_on_last_cell_of_its_path,
    press_f12_twice_in_scene, put_a_moving_enemy_with_a_path_in_cell,
    run_a_frame_with_debug_interface, run_frames_with_commands,
};
use crate::view::{CAMERA_ZOOM_AT_THE_START, determine_view_camera_based_on_debug_info};
use crate::world_constants::TILE_SIZE;
use crate::{SOUND_KINDS, SoundKind, is_sound_to_play, setup_game};
use fenrir_utils::math::{
    METER, calculate_cell_under_collider, calculate_center_collider, calculate_distance_per_tick,
    calculate_screen_rect_in_world, convert_irect_to_frect,
};
use fenrir_utils::physics::{TICKS_PER_SECOND, check_collision_recs};
use fenrir_utils::types::{Camera2D, FRect, IRect};
use glam::{IVec2, Vec2};

const BOMB_LIMIT_OF_THE_PLAYER_WHO_CHOOSES_NEXT_LEVEL: i32 = 3;
const CELL_OF_THE_DESTRUCTIBLE_WALL_BESIDE_THE_BOMB: IVec2 = IVec2::new(2, 1);
const CELL_OF_THE_SOLID_WALL_BESIDE_THE_BOMB: IVec2 = IVec2::new(0, 1);
const DISTANCES_OF_THE_WALLS_ON_EACH_ARM: [i32; 2] = [1, 2];
const LIVES_OF_THE_PLAYER_WHO_CHOOSES_NEXT_LEVEL: i32 = 2;

fn drop_bomb_walk_one_cell_and_drop_again(game: &mut GameInfo<'_>) {
    const CURRENT_TICKS_DROPPING_A_BOMB: usize = 1;
    run_frames_with_commands(
        game,
        &[InputCommand::KeyDropBomb],
        CURRENT_TICKS_DROPPING_A_BOMB,
    );
    run_frames_with_commands(
        game,
        &[InputCommand::KeyMoveRight],
        calculate_ticks_of_one_cell_of_player(),
    );
    run_frames_with_commands(
        game,
        &[InputCommand::KeyDropBomb],
        CURRENT_TICKS_DROPPING_A_BOMB,
    );
}

fn run_frames_until_first_enemy_holds_a_path(game: &mut GameInfo<'_>) {
    for _ in 0..=game.settings.enemy_idle_ticks {
        let Some(world_state_game) = read_world_state_of_game(game.current_scene.as_ref()) else {
            return;
        };
        if world_state_game
            .enemies
            .first()
            .map(|enemy| &enemy.path_length)
            .is_some_and(|path_length| *path_length > 0)
        {
            return;
        }

        run_frames_with_commands(game, &[], 1);
    }
}

#[must_use]
fn walk_onto_door_and_choose_next_level(
    game: &mut GameInfo<'_>,
    level: i32,
    lives: i32,
    bomb_limit: i32,
) -> bool {
    run_frames_with_commands(
        game,
        &[InputCommand::KeyMoveRight],
        calculate_ticks_of_one_cell_of_player(),
    );

    let world_state_game_before_the_switch = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_before_the_switch.is_some(),
        "the world of the test is in the game scene before the switch"
    );
    let Some(world_state_game_before_the_switch) = world_state_game_before_the_switch else {
        return false;
    };

    assert!(
        world_state_game_before_the_switch.level_grid.door.visible,
        "the door beside the player is visible before the next level"
    );

    assert!(
        is_collider_on_place_in_cell(
            world_state_game_before_the_switch.player.collider,
            world_state_game_before_the_switch.level_grid.door.cell,
            game.settings.player_size,
            TILE_SIZE,
        ),
        "the player stands on the center of the door when the next level is chosen"
    );

    const EXPECTED_LEVEL_OUTCOME_ON_THE_DOOR: LevelOutcomeKind = LevelOutcomeKind::Won;
    assert!(
        game.level_outcome == EXPECTED_LEVEL_OUTCOME_ON_THE_DOOR,
        "the level is won after the player walked onto the door"
    );

    assert!(
        game.level == level,
        "the level before the next level is the level the test set"
    );

    assert!(
        world_state_game_before_the_switch.player.lives == lives,
        "the lives of the player on the door before the next level are the lives the test set"
    );

    assert!(
        world_state_game_before_the_switch.player.bomb_limit == bomb_limit,
        "the bomb limit of the player on the door before the next level is the limit the test set"
    );

    assert!(
        game.lives_left == lives,
        "the lives left before the next level are the lives the test set"
    );

    const CURRENT_STEPS_CHOOSING_THE_NEXT_LEVEL: usize = 1;
    run_frames_with_commands(
        game,
        &[InputCommand::KeyChoose],
        CURRENT_STEPS_CHOOSING_THE_NEXT_LEVEL,
    );

    true
}

/// Sets up the game of a test with its settings and a camera at the start, and a new game at the
/// level of the start in the game scene, as each Odin test does before its own steps.
///
/// Returns whether the level of the new game is set up, which the helper checks.
#[must_use]
fn set_up_a_new_game_of_the_test(game: &mut GameInfo<'_>, game_settings: GameSettings) -> bool {
    setup_game(
        game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    level_set_up
}

#[test]
fn scene_assert_that_a_bat_does_not_step_into_a_wall() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    world_state_game_world_state.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;

    const CURRENT_ENEMY_CELL: IVec2 = IVec2::new(5, 1);
    const CURRENT_WALL_CELL: IVec2 = IVec2::new(CURRENT_ENEMY_CELL.x + 1, CURRENT_ENEMY_CELL.y);
    if let Some(cell_of_the_solid_wall) = world_state_game_world_state
        .level_grid
        .walls_solid
        .get_mut(world_state_game_world_state.level_grid.wall_solid_count)
    {
        *cell_of_the_solid_wall = CURRENT_WALL_CELL;
    }
    world_state_game_world_state.level_grid.wall_solid_count += 1;

    const CURRENT_ENEMY_KIND: EnemyKind = EnemyKind::Bat;
    const CURRENT_PATH: [IVec2; 2] = [
        CURRENT_WALL_CELL,
        IVec2::new(CURRENT_WALL_CELL.x + 1, CURRENT_WALL_CELL.y),
    ];
    let index_of_the_enemy = put_a_moving_enemy_with_a_path_in_cell(
        world_state_game_world_state,
        CURRENT_ENEMY_KIND,
        CURRENT_ENEMY_CELL,
        &CURRENT_PATH,
        game_settings,
    );
    assert!(
        index_of_the_enemy.is_some(),
        "the bat of the test is put into the world"
    );
    let Some(index_of_the_enemy) = index_of_the_enemy else {
        return;
    };

    let ticks_of_one_cell = calculate_ticks_of_one_cell_of_enemy();
    run_frames_with_commands(&mut game, &[], ticks_of_one_cell);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let target_cell_of_the_enemy = world_state_game_at_the_end
        .enemies
        .get(index_of_the_enemy)
        .map_or_default(|enemy| enemy.target_cell);

    const EXPECTED_TARGET_CELL: IVec2 = CURRENT_ENEMY_CELL;
    assert!(
        target_cell_of_the_enemy == EXPECTED_TARGET_CELL,
        "the bat whose next path cell {CURRENT_WALL_CELL} is a solid wall should keep its target cell {EXPECTED_TARGET_CELL} after the {ticks_of_one_cell} ticks of one cell, its target cell is {target_cell_of_the_enemy}"
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn scene_assert_that_a_destroyed_wall_makes_its_cell_walkable_for_path_finder() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_world_state.player = create_player_in_cell(
        IVec2::new(CURRENT_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;

    const CURRENT_BOMB_CELL: IVec2 = IVec2::new(7, 1);
    const CURRENT_FUSE_TICK: i32 = 1;
    let bomb = Bomb::new(CURRENT_BOMB_CELL, CURRENT_FUSE_TICK, true);
    write_at(
        &mut world_state_game_world_state.bombs,
        world_state_game_world_state.bomb_count,
        bomb,
    );
    world_state_game_world_state.bomb_count += 1;

    const CURRENT_WALL_CELL: IVec2 = IVec2::new(CURRENT_BOMB_CELL.x + 2, CURRENT_BOMB_CELL.y);
    let mut wall = Wall::new(CURRENT_WALL_CELL, true);
    let index_of_the_wall = world_state_game_world_state
        .level_grid
        .wall_destructible_count;
    write_at(
        &mut world_state_game_world_state.level_grid.walls_destructible,
        index_of_the_wall,
        wall,
    );
    world_state_game_world_state
        .level_grid
        .wall_destructible_count += 1;

    const CURRENT_CLOSING_WALL_CELL: IVec2 =
        IVec2::new(CURRENT_WALL_CELL.x + 2, CURRENT_WALL_CELL.y);
    wall = Wall::new(CURRENT_CLOSING_WALL_CELL, true);
    write_at(
        &mut world_state_game_world_state.level_grid.walls_destructible,
        world_state_game_world_state
            .level_grid
            .wall_destructible_count,
        wall,
    );
    world_state_game_world_state
        .level_grid
        .wall_destructible_count += 1;

    const CURRENT_ENEMY_CELL: IVec2 = IVec2::new(CURRENT_WALL_CELL.x + 1, CURRENT_WALL_CELL.y);
    let collider_of_the_enemy =
        calculate_collider_of_size_in_cell(CURRENT_ENEMY_CELL, game_settings.enemy_size, TILE_SIZE);
    let enemy = Enemy::new(
        EnemyKind::Slime,
        collider_of_the_enemy,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Idle,
        0,
        0,
        CURRENT_ENEMY_CELL,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_hits_to_die,
        game_settings.necromancer_spawn_ticks,
    );
    write_at(&mut world_state_game_world_state.enemies, 0, enemy);
    for enemy_index in 1..ENEMY_MAX {
        if let Some(enemy) = world_state_game_world_state.enemies.get_mut(enemy_index) {
            enemy.alive = false;
        }
    }

    let ticks_at_most = 8 * game_settings.enemy_state_ticks;
    for _ in 0..ticks_at_most {
        let cell_of_the_enemy_now = read_world_state_of_game(game.current_scene.as_ref())
            .and_then(|world_state_game| {
                world_state_game.enemies.first().map(|enemy| enemy.collider)
            })
            .map(|collider| calculate_cell_under_collider(collider, TILE_SIZE));
        if cell_of_the_enemy_now == Some(CURRENT_WALL_CELL) {
            break;
        }

        run_frames_with_commands(&mut game, &[], 1);
    }

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    assert!(
        !world_state_game_at_the_end
            .level_grid
            .walls_destructible
            .get(index_of_the_wall)
            .is_none_or(|wall| wall.standing),
        "the wall inside the blast of the test is broken"
    );

    let cell_of_the_enemy = calculate_cell_under_collider(
        world_state_game_at_the_end
            .enemies
            .first()
            .map_or_default(|enemy| enemy.collider),
        TILE_SIZE,
    );

    const EXPECTED_CELL_OF_THE_ENEMY: IVec2 = CURRENT_WALL_CELL;
    assert!(
        cell_of_the_enemy == EXPECTED_CELL_OF_THE_ENEMY,
        "the enemy should walk into the cell {EXPECTED_CELL_OF_THE_ENEMY} of the broken wall, its only way out, it stands in {cell_of_the_enemy}"
    );
}

#[test]
fn scene_assert_that_a_necromancer_does_not_step_into_a_wall() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    world_state_game_world_state.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;

    const CURRENT_ENEMY_CELL: IVec2 = IVec2::new(5, 1);
    const CURRENT_WALL_CELL: IVec2 = IVec2::new(CURRENT_ENEMY_CELL.x + 1, CURRENT_ENEMY_CELL.y);
    if let Some(cell_of_the_solid_wall) = world_state_game_world_state
        .level_grid
        .walls_solid
        .get_mut(world_state_game_world_state.level_grid.wall_solid_count)
    {
        *cell_of_the_solid_wall = CURRENT_WALL_CELL;
    }
    world_state_game_world_state.level_grid.wall_solid_count += 1;

    const CURRENT_ENEMY_KIND: EnemyKind = EnemyKind::Necromancer;
    const CURRENT_PATH: [IVec2; 2] = [
        CURRENT_WALL_CELL,
        IVec2::new(CURRENT_WALL_CELL.x + 1, CURRENT_WALL_CELL.y),
    ];
    let index_of_the_enemy = put_a_moving_enemy_with_a_path_in_cell(
        world_state_game_world_state,
        CURRENT_ENEMY_KIND,
        CURRENT_ENEMY_CELL,
        &CURRENT_PATH,
        game_settings,
    );
    assert!(
        index_of_the_enemy.is_some(),
        "the necromancer of the test is put into the world"
    );
    let Some(index_of_the_enemy) = index_of_the_enemy else {
        return;
    };

    let ticks_of_one_cell = calculate_ticks_of_one_cell_of_enemy();
    run_frames_with_commands(&mut game, &[], ticks_of_one_cell);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let target_cell_of_the_enemy = world_state_game_at_the_end
        .enemies
        .get(index_of_the_enemy)
        .map_or_default(|enemy| enemy.target_cell);

    const EXPECTED_TARGET_CELL: IVec2 = CURRENT_ENEMY_CELL;
    assert!(
        target_cell_of_the_enemy == EXPECTED_TARGET_CELL,
        "the necromancer whose next path cell {CURRENT_WALL_CELL} is a solid wall should keep its target cell {EXPECTED_TARGET_CELL} after the {ticks_of_one_cell} ticks of one cell, its target cell is {target_cell_of_the_enemy}"
    );
}

#[test]
fn scene_assert_that_a_skeleton_does_not_step_into_a_wall() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    world_state_game_world_state.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;

    const CURRENT_ENEMY_CELL: IVec2 = IVec2::new(5, 1);
    const CURRENT_WALL_CELL: IVec2 = IVec2::new(CURRENT_ENEMY_CELL.x + 1, CURRENT_ENEMY_CELL.y);
    if let Some(cell_of_the_solid_wall) = world_state_game_world_state
        .level_grid
        .walls_solid
        .get_mut(world_state_game_world_state.level_grid.wall_solid_count)
    {
        *cell_of_the_solid_wall = CURRENT_WALL_CELL;
    }
    world_state_game_world_state.level_grid.wall_solid_count += 1;

    const CURRENT_ENEMY_KIND: EnemyKind = EnemyKind::Skeleton;
    const CURRENT_PATH: [IVec2; 2] = [
        CURRENT_WALL_CELL,
        IVec2::new(CURRENT_WALL_CELL.x + 1, CURRENT_WALL_CELL.y),
    ];
    let index_of_the_enemy = put_a_moving_enemy_with_a_path_in_cell(
        world_state_game_world_state,
        CURRENT_ENEMY_KIND,
        CURRENT_ENEMY_CELL,
        &CURRENT_PATH,
        game_settings,
    );
    assert!(
        index_of_the_enemy.is_some(),
        "the skeleton of the test is put into the world"
    );
    let Some(index_of_the_enemy) = index_of_the_enemy else {
        return;
    };

    let ticks_of_one_cell = calculate_ticks_of_one_cell_of_enemy();
    run_frames_with_commands(&mut game, &[], ticks_of_one_cell);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let target_cell_of_the_enemy = world_state_game_at_the_end
        .enemies
        .get(index_of_the_enemy)
        .map_or_default(|enemy| enemy.target_cell);

    const EXPECTED_TARGET_CELL: IVec2 = CURRENT_ENEMY_CELL;
    assert!(
        target_cell_of_the_enemy == EXPECTED_TARGET_CELL,
        "the skeleton whose next path cell {CURRENT_WALL_CELL} is a solid wall should keep its target cell {EXPECTED_TARGET_CELL} after the {ticks_of_one_cell} ticks of one cell, its target cell is {target_cell_of_the_enemy}"
    );
}

#[test]
fn scene_assert_that_a_slime_does_not_step_into_a_wall() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    world_state_game_world_state.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;

    const CURRENT_ENEMY_CELL: IVec2 = IVec2::new(5, 1);
    const CURRENT_WALL_CELL: IVec2 = IVec2::new(CURRENT_ENEMY_CELL.x + 1, CURRENT_ENEMY_CELL.y);
    if let Some(cell_of_the_solid_wall) = world_state_game_world_state
        .level_grid
        .walls_solid
        .get_mut(world_state_game_world_state.level_grid.wall_solid_count)
    {
        *cell_of_the_solid_wall = CURRENT_WALL_CELL;
    }
    world_state_game_world_state.level_grid.wall_solid_count += 1;

    const CURRENT_ENEMY_KIND: EnemyKind = EnemyKind::Slime;
    const CURRENT_PATH: [IVec2; 2] = [
        CURRENT_WALL_CELL,
        IVec2::new(CURRENT_WALL_CELL.x + 1, CURRENT_WALL_CELL.y),
    ];
    let index_of_the_enemy = put_a_moving_enemy_with_a_path_in_cell(
        world_state_game_world_state,
        CURRENT_ENEMY_KIND,
        CURRENT_ENEMY_CELL,
        &CURRENT_PATH,
        game_settings,
    );
    assert!(
        index_of_the_enemy.is_some(),
        "the slime of the test is put into the world"
    );
    let Some(index_of_the_enemy) = index_of_the_enemy else {
        return;
    };

    let ticks_of_one_cell = calculate_ticks_of_one_cell_of_enemy();
    run_frames_with_commands(&mut game, &[], ticks_of_one_cell);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let target_cell_of_the_enemy = world_state_game_at_the_end
        .enemies
        .get(index_of_the_enemy)
        .map_or_default(|enemy| enemy.target_cell);

    const EXPECTED_TARGET_CELL: IVec2 = CURRENT_ENEMY_CELL;
    assert!(
        target_cell_of_the_enemy == EXPECTED_TARGET_CELL,
        "the slime whose next path cell {CURRENT_WALL_CELL} is a solid wall should keep its target cell {EXPECTED_TARGET_CELL} after the {ticks_of_one_cell} ticks of one cell, its target cell is {target_cell_of_the_enemy}"
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn scene_assert_that_an_enemy_does_not_enter_a_cell_with_a_bomb() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    world_state_game_world_state.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    const CURRENT_ENEMY_CELL: IVec2 = IVec2::new(5, 1);
    let collider_of_the_enemy =
        calculate_collider_of_size_in_cell(CURRENT_ENEMY_CELL, game_settings.enemy_size, TILE_SIZE);

    const CURRENT_PATH_STEP: usize = 0;
    const CURRENT_STATE_TICK: i32 = 0;
    let enemy = Enemy::new(
        EnemyKind::Slime,
        collider_of_the_enemy,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Moving,
        CURRENT_STATE_TICK,
        CURRENT_PATH_STEP,
        CURRENT_ENEMY_CELL,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_hits_to_die,
        game_settings.necromancer_spawn_ticks,
    );
    let index_of_the_enemy = world_state_game_world_state.enemy_count;
    write_at(
        &mut world_state_game_world_state.enemies,
        index_of_the_enemy,
        enemy,
    );

    const CURRENT_BOMB_CELL: IVec2 = IVec2::new(CURRENT_ENEMY_CELL.x + 1, CURRENT_ENEMY_CELL.y);
    const CURRENT_PATH: [IVec2; 2] = [
        CURRENT_BOMB_CELL,
        IVec2::new(CURRENT_BOMB_CELL.x + 1, CURRENT_BOMB_CELL.y),
    ];
    if let Some(path) = world_state_game_world_state
        .enemies
        .get_mut(index_of_the_enemy)
        .map(|enemy| &mut enemy.path)
    {
        for (cell_of_the_path, cell) in path.iter_mut().zip(CURRENT_PATH) {
            *cell_of_the_path = cell;
        }
    }

    if let Some(enemy) = world_state_game_world_state
        .enemies
        .get_mut(index_of_the_enemy)
    {
        enemy.path_length = CURRENT_PATH.len();
    }
    world_state_game_world_state.enemy_count += 1;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    let bomb = Bomb::new(CURRENT_BOMB_CELL, game_settings.bomb_fuse_ticks, true);
    write_at(
        &mut world_state_game_world_state.bombs,
        world_state_game_world_state.bomb_count,
        bomb,
    );
    world_state_game_world_state.bomb_count += 1;

    let ticks_of_one_cell = calculate_ticks_of_one_cell_of_enemy();
    run_frames_with_commands(&mut game, &[], ticks_of_one_cell);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let collider_of_the_enemy_at_the_end = world_state_game_at_the_end
        .enemies
        .get(index_of_the_enemy)
        .map_or_default(|enemy| enemy.collider);
    let place_of_the_enemy = IVec2::new(
        collider_of_the_enemy_at_the_end.x,
        collider_of_the_enemy_at_the_end.y,
    );

    const EXPECTED_PLACE: IVec2 = IVec2::new(81 * METER / 100, 17 * METER / 100);
    assert!(
        place_of_the_enemy == EXPECTED_PLACE,
        "the enemy whose next cell {CURRENT_BOMB_CELL} holds a lit bomb should stand on the center {EXPECTED_PLACE} of its own cell after the {ticks_of_one_cell} ticks of one cell, it stands on {place_of_the_enemy}"
    );
}

#[test]
fn scene_assert_that_an_enemy_follows_its_path_to_cell_3_tiles_far() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    world_state_game_world_state.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    const CURRENT_ENEMY_CELL: IVec2 = IVec2::new(5, 1);
    let collider_of_the_enemy =
        calculate_collider_of_size_in_cell(CURRENT_ENEMY_CELL, game_settings.enemy_size, TILE_SIZE);

    const CURRENT_PATH_STEP: usize = 0;
    const CURRENT_STATE_TICK: i32 = 0;
    let enemy = Enemy::new(
        EnemyKind::Slime,
        collider_of_the_enemy,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Moving,
        CURRENT_STATE_TICK,
        CURRENT_PATH_STEP,
        CURRENT_ENEMY_CELL,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_hits_to_die,
        game_settings.necromancer_spawn_ticks,
    );

    write_at(&mut world_state_game_world_state.enemies, 0, enemy);

    const CURRENT_PATH: [IVec2; 3] = [
        IVec2::new(CURRENT_ENEMY_CELL.x + 1, CURRENT_ENEMY_CELL.y),
        IVec2::new(CURRENT_ENEMY_CELL.x + 2, CURRENT_ENEMY_CELL.y),
        IVec2::new(CURRENT_ENEMY_CELL.x + 3, CURRENT_ENEMY_CELL.y),
    ];
    if let Some(path) = world_state_game_world_state
        .enemies
        .get_mut(0)
        .map(|enemy| &mut enemy.path)
    {
        for (cell_of_the_path, cell) in path.iter_mut().zip(CURRENT_PATH) {
            *cell_of_the_path = cell;
        }
    }

    if let Some(enemy) = world_state_game_world_state.enemies.get_mut(0) {
        enemy.path_length = CURRENT_PATH.len();
    }
    world_state_game_world_state.enemy_count = 1;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    let ticks_of_the_test =
        usize::try_from(game_settings.enemy_state_ticks).unwrap_or_default() - 1;
    run_frames_with_commands(&mut game, &[], ticks_of_the_test);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let collider_of_the_enemy_at_the_end = world_state_game_at_the_end
        .enemies
        .first()
        .map_or_default(|enemy| enemy.collider);
    let place_of_the_enemy = IVec2::new(
        collider_of_the_enemy_at_the_end.x,
        collider_of_the_enemy_at_the_end.y,
    );

    const EXPECTED_PLACE: IVec2 = IVec2::new(129 * METER / 100, 17 * METER / 100);
    assert!(
        place_of_the_enemy == EXPECTED_PLACE,
        "the enemy should stand on the center {EXPECTED_PLACE} of the cell 3 tiles far at the end of its path, it stands on {place_of_the_enemy}"
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn scene_assert_that_an_enemy_picks_again_until_cell_it_walks_to_is_reachable() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_CELL_OF_THE_PLAYER: IVec2 = IVec2::new(11, 7);
    world_state_game_world_state.player = create_player_in_cell(
        CURRENT_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;

    const CURRENT_CELLS_OF_THE_WALLS: [IVec2; 6] = [
        IVec2::new(1, 2),
        IVec2::new(3, 2),
        IVec2::new(5, 2),
        IVec2::new(7, 2),
        IVec2::new(9, 2),
        IVec2::new(10, 1),
    ];
    for cell_of_the_wall in CURRENT_CELLS_OF_THE_WALLS {
        write_at(
            &mut world_state_game_world_state.level_grid.walls_destructible,
            world_state_game_world_state
                .level_grid
                .wall_destructible_count,
            Wall::new(cell_of_the_wall, true),
        );
        world_state_game_world_state
            .level_grid
            .wall_destructible_count += 1;
    }

    const CURRENT_FIRST_COLUMN_OF_THE_CORRIDOR: i32 = 1;
    const CURRENT_ROW_OF_THE_CORRIDOR: i32 = 1;
    const CURRENT_ENEMY_CELL: IVec2 = IVec2::new(
        CURRENT_FIRST_COLUMN_OF_THE_CORRIDOR,
        CURRENT_ROW_OF_THE_CORRIDOR,
    );
    write_at(
        &mut world_state_game_world_state.enemies,
        0,
        Enemy::new(
            EnemyKind::Slime,
            calculate_collider_of_size_in_cell(
                CURRENT_ENEMY_CELL,
                game_settings.enemy_size,
                TILE_SIZE,
            ),
            IVec2::new(0, 0),
            true,
            0,
            EnemyStateKind::Idle,
            0,
            0,
            CURRENT_ENEMY_CELL,
            game_settings.enemy_max_speed_meters_per_second,
            game_settings.enemy_hits_to_die,
            game_settings.necromancer_spawn_ticks,
        ),
    );
    for enemy_index in 1..ENEMY_MAX {
        if let Some(enemy) = world_state_game_world_state.enemies.get_mut(enemy_index) {
            enemy.alive = false;
        }
    }

    let ticks_at_most = 40 * game_settings.enemy_state_ticks;
    for _ in 0..ticks_at_most {
        let state_kind_of_the_enemy = read_world_state_of_game(game.current_scene.as_ref())
            .and_then(|world_state_game| {
                world_state_game
                    .enemies
                    .first()
                    .map(|enemy| enemy.state_kind)
            });
        if state_kind_of_the_enemy == Some(EnemyStateKind::Moving) {
            break;
        }

        run_frames_with_commands(&mut game, &[], 1);
    }

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let path_length = world_state_game_at_the_end
        .enemies
        .first()
        .map_or_default(|enemy| enemy.path_length);
    assert!(
        path_length >= 1,
        "the enemy in the corridor should start moving on a path of at least 1 step within the ticks of the test, its path holds {path_length} steps"
    );

    let cell_it_walks_to = world_state_game_at_the_end
        .enemies
        .first()
        .map(|enemy| &enemy.path)
        .and_then(|path| path.get(path_length - 1))
        .copied()
        .unwrap_or_default();

    const CURRENT_LAST_COLUMN_OF_THE_CORRIDOR: i32 = 9;
    let the_cell_lies_in_the_corridor = cell_it_walks_to.y == CURRENT_ROW_OF_THE_CORRIDOR
        && cell_it_walks_to.x > CURRENT_FIRST_COLUMN_OF_THE_CORRIDOR
        && cell_it_walks_to.x <= CURRENT_LAST_COLUMN_OF_THE_CORRIDOR;

    const EXPECTED_THE_CELL_LIES_IN_THE_CORRIDOR: bool = true;
    assert!(
        the_cell_lies_in_the_corridor == EXPECTED_THE_CELL_LIES_IN_THE_CORRIDOR,
        "that the cell {cell_it_walks_to} the enemy walks to lies in the corridor right of it, columns 2 to 9 of row 1, should be {EXPECTED_THE_CELL_LIES_IN_THE_CORRIDOR}, it is {the_cell_lies_in_the_corridor}"
    );
}

#[test]
fn scene_assert_that_an_enemy_reaches_last_cell_of_its_path() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    world_state_game.player = create_player_in_cell(
        IVec2::new(1, 1),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game.level_grid.wall_destructible_count = 0;

    let current_ticks_at_most = 8 * game.settings.enemy_state_ticks;
    for _ in 0..current_ticks_at_most {
        if is_enemy_on_last_cell_of_its_path(game.current_scene.as_ref(), 0) {
            break;
        }

        const CURRENT_FRAMES_EACH_CHECK: usize = 1;
        run_frames_with_commands(&mut game, &[], CURRENT_FRAMES_EACH_CHECK);
    }

    let the_enemy_is_on_the_last_cell_of_its_path =
        is_enemy_on_last_cell_of_its_path(game.current_scene.as_ref(), 0);

    const EXPECTED_THE_ENEMY_REACHED_THE_CELL: bool = true;
    assert!(
        the_enemy_is_on_the_last_cell_of_its_path == EXPECTED_THE_ENEMY_REACHED_THE_CELL,
        "that the enemy reached the last cell of its path, the cell it walks to, should be {EXPECTED_THE_ENEMY_REACHED_THE_CELL}, it is {the_enemy_is_on_the_last_cell_of_its_path}"
    );
}

#[test]
fn scene_assert_that_an_enemy_stands_still_on_last_cell_of_its_path() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_world_state.player = create_player_in_cell(
        IVec2::new(CURRENT_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;

    const CURRENT_ENEMY_CELL: IVec2 = IVec2::new(5, 1);
    let collider =
        calculate_collider_of_size_in_cell(CURRENT_ENEMY_CELL, game_settings.enemy_size, TILE_SIZE);

    const CURRENT_PATH_STEP: usize = 0;
    const CURRENT_STATE_TICK: i32 = 0;
    let enemy = Enemy::new(
        EnemyKind::Slime,
        collider,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Moving,
        CURRENT_STATE_TICK,
        CURRENT_PATH_STEP,
        CURRENT_ENEMY_CELL,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_hits_to_die,
        game_settings.necromancer_spawn_ticks,
    );
    write_at(&mut world_state_game_world_state.enemies, 0, enemy);

    const CURRENT_PATH: [IVec2; 3] = [
        IVec2::new(CURRENT_ENEMY_CELL.x + 1, CURRENT_ENEMY_CELL.y),
        IVec2::new(CURRENT_ENEMY_CELL.x + 2, CURRENT_ENEMY_CELL.y),
        IVec2::new(CURRENT_ENEMY_CELL.x + 2, CURRENT_ENEMY_CELL.y + 1),
    ];
    if let Some(path) = world_state_game_world_state
        .enemies
        .get_mut(0)
        .map(|enemy| &mut enemy.path)
    {
        for (cell_of_the_path, cell) in path.iter_mut().zip(CURRENT_PATH) {
            *cell_of_the_path = cell;
        }
    }

    if let Some(enemy) = world_state_game_world_state.enemies.get_mut(0) {
        enemy.path_length = CURRENT_PATH.len();
    }

    let ticks_of_the_test =
        usize::try_from(game_settings.enemy_state_ticks).unwrap_or_default() - 1;
    run_frames_with_commands(&mut game, &[], ticks_of_the_test);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let velocity_of_the_enemy = world_state_game_at_the_end
        .enemies
        .first()
        .map_or_default(|enemy| enemy.velocity);

    const EXPECTED_VELOCITY: IVec2 = IVec2::new(0, 0);
    assert!(
        velocity_of_the_enemy == EXPECTED_VELOCITY,
        "the velocity of the enemy on the last cell of its path should be {EXPECTED_VELOCITY}, it is {velocity_of_the_enemy}"
    );
}

#[test]
fn scene_assert_that_an_enemy_stays_in_place_while_another_enemy_walks_over_it() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_world_state.player = create_player_in_cell(
        IVec2::new(CURRENT_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );

    const CURRENT_COLUMN_OF_THE_ENEMIES: i32 = CURRENT_COLUMN + 1;
    let collider = calculate_collider_of_size_in_cell(
        IVec2::new(CURRENT_COLUMN_OF_THE_ENEMIES, CURRENT_ROW),
        game_settings.enemy_size,
        TILE_SIZE,
    );

    const CURRENT_PATH_STEP: usize = 0;
    const CURRENT_STATE_TICK: i32 = 0;
    let enemy_standing = Enemy::new(
        EnemyKind::Slime,
        collider,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Idle,
        CURRENT_STATE_TICK,
        CURRENT_PATH_STEP,
        IVec2::new(CURRENT_COLUMN_OF_THE_ENEMIES, CURRENT_ROW),
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_hits_to_die,
        game_settings.necromancer_spawn_ticks,
    );
    write_at(&mut world_state_game_world_state.enemies, 1, enemy_standing);
    if let Some(enemy) = world_state_game_world_state.enemies.get_mut(1) {
        enemy.path_length = 0;
    }
    let enemy_walking = Enemy::new(
        EnemyKind::Slime,
        collider,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Moving,
        CURRENT_STATE_TICK,
        CURRENT_PATH_STEP,
        IVec2::new(CURRENT_COLUMN_OF_THE_ENEMIES, CURRENT_ROW),
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_hits_to_die,
        game_settings.necromancer_spawn_ticks,
    );
    write_at(&mut world_state_game_world_state.enemies, 0, enemy_walking);
    if let Some(cell_of_the_path) = world_state_game_world_state
        .enemies
        .get_mut(0)
        .map(|enemy| &mut enemy.path)
        .and_then(|path| path.get_mut(CURRENT_PATH_STEP))
    {
        *cell_of_the_path = IVec2::new(CURRENT_COLUMN, CURRENT_ROW);
    }
    if let Some(enemy) = world_state_game_world_state.enemies.get_mut(0) {
        enemy.path_length = 1;
    }

    const CURRENT_ENEMY_COUNT: usize = 2;
    world_state_game_world_state.enemy_count = CURRENT_ENEMY_COUNT;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    const CURRENT_TICKS: usize = 1;
    run_frames_with_commands(&mut game, &[], CURRENT_TICKS);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let x_of_the_standing_enemy = world_state_game_at_the_end
        .enemies
        .get(1)
        .map_or_default(|enemy| enemy.collider)
        .x;

    const EXPECTED_X_OF_THE_STANDING_ENEMY: i32 = 33 * METER / 100;
    assert!(
        x_of_the_standing_enemy == EXPECTED_X_OF_THE_STANDING_ENEMY,
        "the x of the standing enemy should be {EXPECTED_X_OF_THE_STANDING_ENEMY}, it is {x_of_the_standing_enemy}"
    );
}

#[test]
fn scene_assert_that_an_enemy_stops_on_center_of_last_cell_of_its_path() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_world_state.player = create_player_in_cell(
        IVec2::new(CURRENT_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;

    const CURRENT_ENEMY_CELL: IVec2 = IVec2::new(5, 1);
    let collider =
        calculate_collider_of_size_in_cell(CURRENT_ENEMY_CELL, game_settings.enemy_size, TILE_SIZE);

    const CURRENT_PATH_STEP: usize = 0;
    const CURRENT_STATE_TICK: i32 = 0;
    let enemy = Enemy::new(
        EnemyKind::Slime,
        collider,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Moving,
        CURRENT_STATE_TICK,
        CURRENT_PATH_STEP,
        CURRENT_ENEMY_CELL,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_hits_to_die,
        game_settings.necromancer_spawn_ticks,
    );
    write_at(&mut world_state_game_world_state.enemies, 0, enemy);

    const CURRENT_PATH: [IVec2; 3] = [
        IVec2::new(CURRENT_ENEMY_CELL.x + 1, CURRENT_ENEMY_CELL.y),
        IVec2::new(CURRENT_ENEMY_CELL.x + 2, CURRENT_ENEMY_CELL.y),
        IVec2::new(CURRENT_ENEMY_CELL.x + 2, CURRENT_ENEMY_CELL.y + 1),
    ];
    if let Some(path) = world_state_game_world_state
        .enemies
        .get_mut(0)
        .map(|enemy| &mut enemy.path)
    {
        for (cell_of_the_path, cell) in path.iter_mut().zip(CURRENT_PATH) {
            *cell_of_the_path = cell;
        }
    }

    if let Some(enemy) = world_state_game_world_state.enemies.get_mut(0) {
        enemy.path_length = CURRENT_PATH.len();
    }

    let ticks_of_the_test =
        usize::try_from(game_settings.enemy_state_ticks).unwrap_or_default() - 1;
    run_frames_with_commands(&mut game, &[], ticks_of_the_test);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let collider_of_the_enemy_at_the_end = world_state_game_at_the_end
        .enemies
        .first()
        .map_or_default(|enemy| enemy.collider);
    let place_of_the_enemy = IVec2::new(
        collider_of_the_enemy_at_the_end.x,
        collider_of_the_enemy_at_the_end.y,
    );

    const EXPECTED_PLACE: IVec2 = IVec2::new(113 * METER / 100, 33 * METER / 100);
    assert!(
        place_of_the_enemy == EXPECTED_PLACE,
        "the enemy should stand on the center {EXPECTED_PLACE} of the last cell of its path, it stands on {place_of_the_enemy}"
    );
}

#[test]
fn scene_assert_that_an_enemy_that_cannot_reach_any_cell_does_not_move() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_world_state.player = create_player_in_cell(
        IVec2::new(CURRENT_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    let collider = calculate_collider_of_size_in_cell(
        IVec2::new(CURRENT_COLUMN + 2, CURRENT_ROW + 2),
        game_settings.enemy_size,
        TILE_SIZE,
    );
    let state_tick_before_the_end_of_idle = game_settings.enemy_idle_ticks - 1;
    let enemy = Enemy::new(
        EnemyKind::Slime,
        collider,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Idle,
        state_tick_before_the_end_of_idle,
        0,
        IVec2::new(CURRENT_COLUMN + 2, CURRENT_ROW + 2),
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_hits_to_die,
        game_settings.necromancer_spawn_ticks,
    );
    write_at(&mut world_state_game_world_state.enemies, 0, enemy);
    for enemy_index in 1..ENEMY_MAX {
        if let Some(enemy) = world_state_game_world_state.enemies.get_mut(enemy_index) {
            enemy.alive = false;
        }
    }

    const CURRENT_WALL_CELLS: [IVec2; 4] = [
        IVec2::new(CURRENT_COLUMN + 3, CURRENT_ROW + 2),
        IVec2::new(CURRENT_COLUMN + 1, CURRENT_ROW + 2),
        IVec2::new(CURRENT_COLUMN + 2, CURRENT_ROW + 3),
        IVec2::new(CURRENT_COLUMN + 2, CURRENT_ROW + 1),
    ];
    for (wall_index, cell) in CURRENT_WALL_CELLS.into_iter().enumerate() {
        let wall = Wall::new(cell, true);
        write_at(
            &mut world_state_game_world_state.level_grid.walls_destructible,
            wall_index,
            wall,
        );
    }

    const CURRENT_STEPS: usize = 1;
    run_frames_with_commands(&mut game, &[], CURRENT_STEPS);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let velocity_of_the_enemy = world_state_game_at_the_end
        .enemies
        .first()
        .map_or_default(|enemy| enemy.velocity);

    const EXPECTED_VELOCITY: IVec2 = IVec2::new(0, 0);
    assert!(
        velocity_of_the_enemy == EXPECTED_VELOCITY,
        "the velocity of an enemy that reaches no cell should be {EXPECTED_VELOCITY}, it is {velocity_of_the_enemy}"
    );
}

#[test]
fn scene_assert_that_an_enemy_that_cannot_reach_any_cell_stays_idle() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_world_state.player = create_player_in_cell(
        IVec2::new(CURRENT_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    let collider = calculate_collider_of_size_in_cell(
        IVec2::new(CURRENT_COLUMN + 2, CURRENT_ROW + 2),
        game_settings.enemy_size,
        TILE_SIZE,
    );
    let state_tick_before_the_end_of_idle = game_settings.enemy_idle_ticks - 1;
    let enemy = Enemy::new(
        EnemyKind::Slime,
        collider,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Idle,
        state_tick_before_the_end_of_idle,
        0,
        IVec2::new(CURRENT_COLUMN + 2, CURRENT_ROW + 2),
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_hits_to_die,
        game_settings.necromancer_spawn_ticks,
    );
    write_at(&mut world_state_game_world_state.enemies, 0, enemy);
    for enemy_index in 1..ENEMY_MAX {
        if let Some(enemy) = world_state_game_world_state.enemies.get_mut(enemy_index) {
            enemy.alive = false;
        }
    }

    const CURRENT_WALL_CELLS: [IVec2; 4] = [
        IVec2::new(CURRENT_COLUMN + 3, CURRENT_ROW + 2),
        IVec2::new(CURRENT_COLUMN + 1, CURRENT_ROW + 2),
        IVec2::new(CURRENT_COLUMN + 2, CURRENT_ROW + 3),
        IVec2::new(CURRENT_COLUMN + 2, CURRENT_ROW + 1),
    ];
    for (wall_index, cell) in CURRENT_WALL_CELLS.into_iter().enumerate() {
        let wall = Wall::new(cell, true);
        write_at(
            &mut world_state_game_world_state.level_grid.walls_destructible,
            wall_index,
            wall,
        );
    }

    const CURRENT_STEPS: usize = 1;
    run_frames_with_commands(&mut game, &[], CURRENT_STEPS);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let state_kind_of_the_enemy = world_state_game_at_the_end
        .enemies
        .first()
        .map_or_default(|enemy| enemy.state_kind);

    const EXPECTED_STATE: EnemyStateKind = EnemyStateKind::Idle;
    assert!(
        state_kind_of_the_enemy == EXPECTED_STATE,
        "the state of an enemy that reaches no cell should be {EXPECTED_STATE:?}, it is {state_kind_of_the_enemy:?}"
    );
}

#[test]
fn scene_assert_that_an_enemy_that_reached_a_reachable_cell_is_moving() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_world_state.player = create_player_in_cell(
        IVec2::new(CURRENT_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;

    let ticks_at_most = 8 * game_settings.enemy_state_ticks;
    for _ in 0..ticks_at_most {
        if is_enemy_on_last_cell_of_its_path(game.current_scene.as_ref(), 0) {
            break;
        }

        run_frames_with_commands(&mut game, &[], 1);
    }

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let state_kind_of_the_enemy = world_state_game_at_the_end
        .enemies
        .first()
        .map_or_default(|enemy| enemy.state_kind);

    const EXPECTED_STATE: EnemyStateKind = EnemyStateKind::Moving;
    assert!(
        state_kind_of_the_enemy == EXPECTED_STATE,
        "the state of the enemy after the ticks should be {EXPECTED_STATE:?}, it is {state_kind_of_the_enemy:?}"
    );
}

#[test]
fn scene_assert_that_an_enemy_that_starts_moving_holds_a_path_of_walkable_cells() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_world_state.player = create_player_in_cell(
        IVec2::new(CURRENT_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;

    let ticks_at_most = 8 * game_settings.enemy_state_ticks;
    for _ in 0..ticks_at_most {
        let state_kind_of_the_enemy = read_world_state_of_game(game.current_scene.as_ref())
            .and_then(|world_state_game| {
                world_state_game
                    .enemies
                    .first()
                    .map(|enemy| enemy.state_kind)
            });
        if state_kind_of_the_enemy == Some(EnemyStateKind::Moving) {
            break;
        }

        run_frames_with_commands(&mut game, &[], 1);
    }

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    assert!(
        world_state_game_at_the_end
            .enemies
            .first()
            .map(|enemy| &enemy.state_kind)
            == Some(&EnemyStateKind::Moving),
        "the enemy of the test starts moving within the ticks of the test"
    );

    let path_length_of_the_enemy = world_state_game_at_the_end
        .enemies
        .first()
        .map_or_default(|enemy| enemy.path_length);
    assert!(
        path_length_of_the_enemy >= 1,
        "the path of the moving enemy holds at least 1 step"
    );

    let mut pillar_cells_in_the_path = 0;
    let steps_of_the_path: &[IVec2] = world_state_game_at_the_end
        .enemies
        .first()
        .map(|enemy| &enemy.path)
        .and_then(|path| path.get(..path_length_of_the_enemy))
        .unwrap_or(&[]);
    for cell in steps_of_the_path {
        if is_cell_a_pillar(
            cell.x,
            cell.y,
            world_state_game_at_the_end.level_grid.level_size,
        ) {
            pillar_cells_in_the_path += 1;
        }
    }

    const EXPECTED_PILLAR_CELLS_IN_THE_PATH: i32 = 0;
    assert!(
        pillar_cells_in_the_path == EXPECTED_PILLAR_CELLS_IN_THE_PATH,
        "the cells of the path that are a pillar in a level without destructible walls should be {EXPECTED_PILLAR_CELLS_IN_THE_PATH}, they are {pillar_cells_in_the_path}"
    );
}

#[test]
fn scene_assert_that_an_enemy_walks_over_another_enemy() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_world_state.player = create_player_in_cell(
        IVec2::new(CURRENT_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );

    const CURRENT_COLUMN_OF_THE_ENEMIES: i32 = CURRENT_COLUMN + 1;
    let collider = calculate_collider_of_size_in_cell(
        IVec2::new(CURRENT_COLUMN_OF_THE_ENEMIES, CURRENT_ROW),
        game_settings.enemy_size,
        TILE_SIZE,
    );

    const CURRENT_PATH_STEP: usize = 0;
    const CURRENT_STATE_TICK: i32 = 0;
    let enemy_standing = Enemy::new(
        EnemyKind::Slime,
        collider,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Idle,
        CURRENT_STATE_TICK,
        CURRENT_PATH_STEP,
        IVec2::new(CURRENT_COLUMN_OF_THE_ENEMIES, CURRENT_ROW),
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_hits_to_die,
        game_settings.necromancer_spawn_ticks,
    );
    write_at(&mut world_state_game_world_state.enemies, 1, enemy_standing);
    if let Some(enemy) = world_state_game_world_state.enemies.get_mut(1) {
        enemy.path_length = 0;
    }
    let enemy_walking = Enemy::new(
        EnemyKind::Slime,
        collider,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Moving,
        CURRENT_STATE_TICK,
        CURRENT_PATH_STEP,
        IVec2::new(CURRENT_COLUMN_OF_THE_ENEMIES, CURRENT_ROW),
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_hits_to_die,
        game_settings.necromancer_spawn_ticks,
    );
    write_at(&mut world_state_game_world_state.enemies, 0, enemy_walking);
    if let Some(cell_of_the_path) = world_state_game_world_state
        .enemies
        .get_mut(0)
        .map(|enemy| &mut enemy.path)
        .and_then(|path| path.get_mut(CURRENT_PATH_STEP))
    {
        *cell_of_the_path = IVec2::new(CURRENT_COLUMN, CURRENT_ROW);
    }
    if let Some(enemy) = world_state_game_world_state.enemies.get_mut(0) {
        enemy.path_length = 1;
    }

    const CURRENT_ENEMY_COUNT: usize = 2;
    world_state_game_world_state.enemy_count = CURRENT_ENEMY_COUNT;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    const CURRENT_TICKS: usize = 1;
    run_frames_with_commands(&mut game, &[], CURRENT_TICKS);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    const CURRENT_X_AT_THE_START: i32 = 33 * METER / 100;
    let expected_x = CURRENT_X_AT_THE_START
        - calculate_distance_per_tick(SETTINGS_AT_START.enemy_max_speed_meters_per_second);
    let x_of_the_walking_enemy = world_state_game_at_the_end
        .enemies
        .first()
        .map_or_default(|enemy| enemy.collider)
        .x;
    assert!(
        x_of_the_walking_enemy == expected_x,
        "the x of the walking enemy should be {expected_x}, it is {x_of_the_walking_enemy}"
    );
}

#[test]
fn scene_assert_that_bat_flies_toward_player() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or_default();

    const CURRENT_CELL_OF_THE_BAT: IVec2 = IVec2::new(11, 7);
    write_at(
        &mut world_state_game_at_the_start.enemies,
        0,
        create_enemy_in_cell(
            EnemyKind::Bat,
            CURRENT_CELL_OF_THE_BAT,
            game.settings.enemy_size,
            game.settings.enemy_max_speed_meters_per_second,
            game.settings.enemy_hits_to_die,
            game.settings.necromancer_spawn_ticks,
            TILE_SIZE,
        ),
    );
    world_state_game_at_the_start.enemy_count = 1;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or_default();

    run_frames_until_first_enemy_holds_a_path(&mut game);

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let path_length = world_state_game
        .enemies
        .first()
        .map_or_default(|enemy| enemy.path_length);
    assert!(
        path_length > 0,
        "the bat should hold a path after its idle time, its path holds {path_length} cells"
    );

    let last_cell_of_the_path = world_state_game
        .enemies
        .first()
        .map(|enemy| &enemy.path)
        .and_then(|path| path.get(path_length - 1))
        .copied()
        .unwrap_or_default();

    const EXPECTED_LAST_CELL: IVec2 = IVec2::new(1, 1);
    assert!(
        last_cell_of_the_path == EXPECTED_LAST_CELL,
        "the path of a bat in the far corner of the level should end on the cell of the player {EXPECTED_LAST_CELL}, it ends on {last_cell_of_the_path}"
    );
}

#[test]
fn scene_assert_that_blast_breaks_destructible_wall() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    world_state_game_world_state.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();
    let wall_beside_the_bomb = Wall::new(CELL_OF_THE_DESTRUCTIBLE_WALL_BESIDE_THE_BOMB, true);
    write_at(
        &mut world_state_game_world_state.level_grid.walls_destructible,
        world_state_game_world_state
            .level_grid
            .wall_destructible_count,
        wall_beside_the_bomb,
    );
    world_state_game_world_state
        .level_grid
        .wall_destructible_count += 1;

    if let Some(cell_of_the_solid_wall) = world_state_game_world_state
        .level_grid
        .walls_solid
        .get_mut(world_state_game_world_state.level_grid.wall_solid_count)
    {
        *cell_of_the_solid_wall = CELL_OF_THE_SOLID_WALL_BESIDE_THE_BOMB;
    }
    world_state_game_world_state.level_grid.wall_solid_count += 1;

    let (_cell_of_the_bomb, ticks_since_the_drop) =
        drop_a_bomb_and_walk_down_out_of_its_blast(&mut game);
    run_frames_with_commands(
        &mut game,
        &[],
        usize::try_from(game_settings.bomb_fuse_ticks).unwrap_or_default() - ticks_since_the_drop,
    );

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let mut standing_walls_on_the_cell = 0;
    let level_grid = &world_state_game_at_the_end.level_grid;
    for index in 0..level_grid.wall_destructible_count {
        let wall = level_grid
            .walls_destructible
            .get(index)
            .copied()
            .unwrap_or_default();
        if wall.cell == CELL_OF_THE_DESTRUCTIBLE_WALL_BESIDE_THE_BOMB && wall.standing {
            standing_walls_on_the_cell += 1;
        }
    }

    const EXPECTED_STANDING_WALLS_ON_THE_CELL: i32 = 0;
    assert!(
        standing_walls_on_the_cell == EXPECTED_STANDING_WALLS_ON_THE_CELL,
        "the standing destructible walls at the cell {CELL_OF_THE_DESTRUCTIBLE_WALL_BESIDE_THE_BOMB} in the blast after the explosion should be {EXPECTED_STANDING_WALLS_ON_THE_CELL}, they are {standing_walls_on_the_cell}"
    );
}

#[test]
fn scene_assert_that_blast_breaks_first_wall_on_each_arm() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_CELL_OF_THE_BOMB: IVec2 = IVec2::new(5, 5);
    world_state_game_world_state.player = create_player_in_cell(
        CURRENT_CELL_OF_THE_BOMB,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();
    let mut distances_and_indices_of_the_walls =
        [DISTANCES_OF_THE_WALLS_ON_EACH_ARM.map(|distance| (distance, 0_usize)); BLAST_ARM_COUNT];

    let distances_of_the_walls = DISTANCES_OF_THE_WALLS_ON_EACH_ARM;
    assert!(
        distances_of_the_walls
            .last()
            .is_some_and(|distance| *distance <= game_settings.blast_tiles),
        "the walls behind the first walls stand within the reach of the blast"
    );

    let cell_of_the_dropped_bomb =
        calculate_cell_under_collider(world_state_game_world_state.player.collider, TILE_SIZE);
    for (arm_index, walls_of_the_arm) in distances_and_indices_of_the_walls.iter_mut().enumerate() {
        for (distance, index_of_the_wall) in walls_of_the_arm.iter_mut() {
            let cell_of_the_wall =
                calculate_cell_of_arm(cell_of_the_dropped_bomb, arm_index, *distance);
            let wall = Wall::new(cell_of_the_wall, true);
            *index_of_the_wall = world_state_game_world_state
                .level_grid
                .wall_destructible_count;
            write_at(
                &mut world_state_game_world_state.level_grid.walls_destructible,
                world_state_game_world_state
                    .level_grid
                    .wall_destructible_count,
                wall,
            );
            world_state_game_world_state
                .level_grid
                .wall_destructible_count += 1;
        }
    }

    const CURRENT_TICKS_DROPPING_THE_BOMB: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyDropBomb],
        CURRENT_TICKS_DROPPING_THE_BOMB,
    );
    let ticks_until_the_explosion = usize::try_from(game_settings.bomb_fuse_ticks)
        .unwrap_or_default()
        - CURRENT_TICKS_DROPPING_THE_BOMB;
    run_frames_with_commands(&mut game, &[], ticks_until_the_explosion);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let mut standing_first_walls = 0;
    for walls_of_the_arm in distances_and_indices_of_the_walls {
        if walls_of_the_arm
            .first()
            .and_then(|(_, index_of_the_wall)| {
                world_state_game_at_the_end
                    .level_grid
                    .walls_destructible
                    .get(*index_of_the_wall)
                    .map(|wall| &wall.standing)
            })
            .copied()
            .unwrap_or_default()
        {
            standing_first_walls += 1;
        }
    }

    const EXPECTED_STANDING_FIRST_WALLS: i32 = 0;
    assert!(
        standing_first_walls == EXPECTED_STANDING_FIRST_WALLS,
        "the first walls on the arms of the blast that stand after the explosion should be {EXPECTED_STANDING_FIRST_WALLS}, they are {standing_first_walls}"
    );
}

#[test]
fn scene_assert_that_blast_does_not_break_wall_behind_first_wall() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_CELL_OF_THE_BOMB: IVec2 = IVec2::new(5, 5);
    world_state_game_world_state.player = create_player_in_cell(
        CURRENT_CELL_OF_THE_BOMB,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();
    let mut distances_and_indices_of_the_walls =
        [DISTANCES_OF_THE_WALLS_ON_EACH_ARM.map(|distance| (distance, 0_usize)); BLAST_ARM_COUNT];

    let distances_of_the_walls = DISTANCES_OF_THE_WALLS_ON_EACH_ARM;
    assert!(
        distances_of_the_walls
            .last()
            .is_some_and(|distance| *distance <= game_settings.blast_tiles),
        "the walls behind the first walls stand within the reach of the blast"
    );

    let cell_of_the_dropped_bomb =
        calculate_cell_under_collider(world_state_game_world_state.player.collider, TILE_SIZE);
    for (arm_index, walls_of_the_arm) in distances_and_indices_of_the_walls.iter_mut().enumerate() {
        for (distance, index_of_the_wall) in walls_of_the_arm.iter_mut() {
            let cell_of_the_wall =
                calculate_cell_of_arm(cell_of_the_dropped_bomb, arm_index, *distance);
            let wall = Wall::new(cell_of_the_wall, true);
            *index_of_the_wall = world_state_game_world_state
                .level_grid
                .wall_destructible_count;
            write_at(
                &mut world_state_game_world_state.level_grid.walls_destructible,
                world_state_game_world_state
                    .level_grid
                    .wall_destructible_count,
                wall,
            );
            world_state_game_world_state
                .level_grid
                .wall_destructible_count += 1;
        }
    }

    const CURRENT_TICKS_DROPPING_THE_BOMB: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyDropBomb],
        CURRENT_TICKS_DROPPING_THE_BOMB,
    );
    let ticks_until_the_explosion = usize::try_from(game_settings.bomb_fuse_ticks)
        .unwrap_or_default()
        - CURRENT_TICKS_DROPPING_THE_BOMB;
    run_frames_with_commands(&mut game, &[], ticks_until_the_explosion);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let mut standing_walls_behind = 0;
    for walls_of_the_arm in distances_and_indices_of_the_walls {
        if walls_of_the_arm
            .get(1)
            .and_then(|(_, index_of_the_wall)| {
                world_state_game_at_the_end
                    .level_grid
                    .walls_destructible
                    .get(*index_of_the_wall)
                    .map(|wall| &wall.standing)
            })
            .copied()
            .unwrap_or_default()
        {
            standing_walls_behind += 1;
        }
    }

    const EXPECTED_STANDING_WALLS_BEHIND: usize = BLAST_ARM_COUNT;
    assert!(
        standing_walls_behind == EXPECTED_STANDING_WALLS_BEHIND,
        "the walls behind the first walls on the arms of the blast that stand after the explosion should be {EXPECTED_STANDING_WALLS_BEHIND}, they are {standing_walls_behind}"
    );
}

#[test]
fn scene_assert_that_blast_in_open_field_throws_particles_from_all_9_cells_of_its_cross() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_CELL_OF_THE_BOMB: IVec2 = IVec2::new(5, 5);
    world_state_game_at_the_start.player = create_player_in_cell(
        CURRENT_CELL_OF_THE_BOMB,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or_default();
    let (_cell_of_the_bomb, ticks_since_the_drop) =
        drop_a_bomb_and_walk_down_out_of_its_blast(&mut game);
    run_frames_with_commands(
        &mut game,
        &[],
        usize::try_from(game_settings.bomb_fuse_ticks).unwrap_or_default() - ticks_since_the_drop,
    );

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const EXPECTED_PARTICLE_COUNT: usize = 27;
    assert!(
        world_state_game.particle_count == EXPECTED_PARTICLE_COUNT,
        "the particles of the world after the blast of a cross of 9 cells should be {EXPECTED_PARTICLE_COUNT}, 3 for each cell, they are {}",
        world_state_game.particle_count
    );
}

#[test]
fn scene_assert_that_blast_leaves_solid_wall_standing() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    world_state_game_world_state.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();
    let wall_beside_the_bomb = Wall::new(CELL_OF_THE_DESTRUCTIBLE_WALL_BESIDE_THE_BOMB, true);
    write_at(
        &mut world_state_game_world_state.level_grid.walls_destructible,
        world_state_game_world_state
            .level_grid
            .wall_destructible_count,
        wall_beside_the_bomb,
    );
    world_state_game_world_state
        .level_grid
        .wall_destructible_count += 1;

    if let Some(cell_of_the_solid_wall) = world_state_game_world_state
        .level_grid
        .walls_solid
        .get_mut(world_state_game_world_state.level_grid.wall_solid_count)
    {
        *cell_of_the_solid_wall = CELL_OF_THE_SOLID_WALL_BESIDE_THE_BOMB;
    }
    world_state_game_world_state.level_grid.wall_solid_count += 1;

    let (_cell_of_the_bomb, ticks_since_the_drop) =
        drop_a_bomb_and_walk_down_out_of_its_blast(&mut game);
    run_frames_with_commands(
        &mut game,
        &[],
        usize::try_from(game_settings.bomb_fuse_ticks).unwrap_or_default() - ticks_since_the_drop,
    );

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let mut the_solid_wall_stands = false;
    let level_grid = &world_state_game_at_the_end.level_grid;
    for cell_of_the_solid_wall in level_grid
        .walls_solid
        .get(..level_grid.wall_solid_count)
        .unwrap_or(&[])
    {
        if *cell_of_the_solid_wall == CELL_OF_THE_SOLID_WALL_BESIDE_THE_BOMB {
            the_solid_wall_stands = true;
        }
    }

    const EXPECTED_THE_SOLID_WALL_STANDS: bool = true;
    assert!(
        the_solid_wall_stands == EXPECTED_THE_SOLID_WALL_STANDS,
        "that the solid wall at the cell {CELL_OF_THE_SOLID_WALL_BESIDE_THE_BOMB} in the blast is still in the solid walls after the explosion should be {EXPECTED_THE_SOLID_WALL_STANDS}, it is {the_solid_wall_stands}"
    );
}

#[test]
fn scene_assert_that_blast_throws_particles_from_every_cell_of_its_cross() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or_default();
    let (_cell_of_the_bomb, ticks_since_the_drop) =
        drop_a_bomb_and_walk_down_out_of_its_blast(&mut game);
    run_frames_with_commands(
        &mut game,
        &[],
        usize::try_from(game_settings.bomb_fuse_ticks).unwrap_or_default() - ticks_since_the_drop,
    );

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const EXPECTED_PARTICLE_COUNT: usize = 15;
    assert!(
        world_state_game.particle_count == EXPECTED_PARTICLE_COUNT,
        "the particles of the world after the blast of a cross of 5 cells should be {EXPECTED_PARTICLE_COUNT}, they are {}",
        world_state_game.particle_count
    );
}

/// Puts a slime that stands idle on a cell into the next free slot of the enemies of a world.
fn put_an_idle_slime_in_cell_of_the_test(
    world_state_game: &mut SceneGameSimulationState,
    cell_of_the_enemy: IVec2,
    game_settings: GameSettings,
) {
    let enemy_collider =
        calculate_collider_of_size_in_cell(cell_of_the_enemy, game_settings.enemy_size, TILE_SIZE);
    let enemy = Enemy::new(
        EnemyKind::Slime,
        enemy_collider,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Idle,
        0,
        0,
        cell_of_the_enemy,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_hits_to_die,
        game_settings.necromancer_spawn_ticks,
    );
    write_at(
        &mut world_state_game.enemies,
        world_state_game.enemy_count,
        enemy,
    );
    world_state_game.enemy_count += 1;
}

#[test]
fn scene_assert_that_bomb_does_not_kill_player_who_walked_out_of_blast() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_PLAYER_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_world_state.player = create_player_in_cell(
        IVec2::new(CURRENT_PLAYER_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;

    let ticks_of_the_test = game_settings.bomb_fuse_ticks;
    game.settings.enemy_idle_ticks = ticks_of_the_test + 1;

    let cell_of_the_bomb =
        calculate_cell_under_collider(world_state_game_world_state.player.collider, TILE_SIZE);
    let cell_of_the_enemy = IVec2::new(cell_of_the_bomb.x + game_settings.blast_tiles, CURRENT_ROW);
    put_an_idle_slime_in_cell_of_the_test(
        world_state_game_world_state,
        cell_of_the_enemy,
        game_settings,
    );
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    let (_cell_of_the_bomb, ticks_since_the_drop) =
        drop_a_bomb_and_walk_down_out_of_its_blast(&mut game);
    let ticks_of_the_rest_of_the_fuse =
        usize::try_from(game_settings.bomb_fuse_ticks).unwrap_or_default() - ticks_since_the_drop;
    run_frames_with_commands(&mut game, &[], ticks_of_the_rest_of_the_fuse);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let place_of_the_player = IVec2::new(
        world_state_game_at_the_end.player.collider.x,
        world_state_game_at_the_end.player.collider.y,
    );

    const EXPECTED_PLACE_AFTER_WALKING_AWAY: IVec2 = IVec2::new(18 * METER / 100, 66 * METER / 100);
    assert!(
        place_of_the_player == EXPECTED_PLACE_AFTER_WALKING_AWAY,
        "the place of the player who walked out of the blast should still be {EXPECTED_PLACE_AFTER_WALKING_AWAY} at the explosion, it is {place_of_the_player}"
    );
}

#[test]
fn scene_assert_that_bomb_ends_both_enemies_in_its_blast() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    world_state_game_world_state.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();
    let ticks_from_the_drop = usize::try_from(game_settings.bomb_fuse_ticks).unwrap_or_default();
    game.settings.enemy_idle_ticks = i32::try_from(ticks_from_the_drop).unwrap_or_default() + 1;

    let cell_of_the_bomb =
        calculate_cell_under_collider(world_state_game_world_state.player.collider, TILE_SIZE);
    let blast_tiles = game_settings.blast_tiles;
    let cells_of_the_enemies = [
        IVec2::new(cell_of_the_bomb.x + 1, cell_of_the_bomb.y),
        IVec2::new(cell_of_the_bomb.x + blast_tiles, cell_of_the_bomb.y),
        IVec2::new(cell_of_the_bomb.x + blast_tiles + 1, cell_of_the_bomb.y),
    ];
    for cell in cells_of_the_enemies {
        put_an_idle_slime_in_cell_of_the_test(world_state_game_world_state, cell, game_settings);
    }

    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    let (_cell_of_the_bomb, ticks_since_the_drop) =
        drop_a_bomb_and_walk_down_out_of_its_blast(&mut game);
    run_frames_with_commands(&mut game, &[], ticks_from_the_drop - ticks_since_the_drop);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let mut enemies_in_the_blast_alive = 0;

    const CURRENT_ENEMIES_IN_THE_BLAST: usize = 2;
    for alive in world_state_game_at_the_end
        .enemies
        .get(..CURRENT_ENEMIES_IN_THE_BLAST)
        .unwrap_or(&[])
        .iter()
        .map(|enemy| &enemy.alive)
    {
        if *alive {
            enemies_in_the_blast_alive += 1;
        }
    }

    const EXPECTED_ENEMIES_IN_THE_BLAST_ALIVE: i32 = 0;
    assert!(
        enemies_in_the_blast_alive == EXPECTED_ENEMIES_IN_THE_BLAST_ALIVE,
        "the enemies in the blast that are alive after the explosion should be {EXPECTED_ENEMIES_IN_THE_BLAST_ALIVE}, they are {enemies_in_the_blast_alive}"
    );
}

#[test]
fn scene_assert_that_bomb_ends_only_2_enemies_in_its_blast() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    world_state_game_world_state.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();
    let ticks_from_the_drop = usize::try_from(game_settings.bomb_fuse_ticks).unwrap_or_default();
    game.settings.enemy_idle_ticks = i32::try_from(ticks_from_the_drop).unwrap_or_default() + 1;

    let cell_of_the_bomb =
        calculate_cell_under_collider(world_state_game_world_state.player.collider, TILE_SIZE);
    let blast_tiles = game_settings.blast_tiles;
    let cells_of_the_enemies = [
        IVec2::new(cell_of_the_bomb.x + 1, cell_of_the_bomb.y),
        IVec2::new(cell_of_the_bomb.x + blast_tiles, cell_of_the_bomb.y),
        IVec2::new(cell_of_the_bomb.x + blast_tiles + 1, cell_of_the_bomb.y),
    ];
    for cell in cells_of_the_enemies {
        put_an_idle_slime_in_cell_of_the_test(world_state_game_world_state, cell, game_settings);
    }

    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    let (_cell_of_the_bomb, ticks_since_the_drop) =
        drop_a_bomb_and_walk_down_out_of_its_blast(&mut game);
    run_frames_with_commands(&mut game, &[], ticks_from_the_drop - ticks_since_the_drop);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    const EXPECTED_ENEMIES_ALIVE: i32 = 1;
    assert!(
        world_state_game_at_the_end.enemies_alive == EXPECTED_ENEMIES_ALIVE,
        "the enemies alive of the world after the explosion should be {EXPECTED_ENEMIES_ALIVE}, they are {}",
        world_state_game_at_the_end.enemies_alive
    );
}

#[test]
fn scene_assert_that_bomb_kills_enemy_in_its_blast() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_PLAYER_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_world_state.player = create_player_in_cell(
        IVec2::new(CURRENT_PLAYER_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;

    let ticks_of_the_test = game_settings.bomb_fuse_ticks;
    game.settings.enemy_idle_ticks = ticks_of_the_test + 1;

    let cell_of_the_bomb =
        calculate_cell_under_collider(world_state_game_world_state.player.collider, TILE_SIZE);
    let cell_of_the_enemy = IVec2::new(cell_of_the_bomb.x + game_settings.blast_tiles, CURRENT_ROW);
    put_an_idle_slime_in_cell_of_the_test(
        world_state_game_world_state,
        cell_of_the_enemy,
        game_settings,
    );
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    let (_cell_of_the_bomb, ticks_since_the_drop) =
        drop_a_bomb_and_walk_down_out_of_its_blast(&mut game);
    let ticks_of_the_rest_of_the_fuse =
        usize::try_from(game_settings.bomb_fuse_ticks).unwrap_or_default() - ticks_since_the_drop;
    run_frames_with_commands(&mut game, &[], ticks_of_the_rest_of_the_fuse);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let alive_of_the_enemy = world_state_game_at_the_end
        .enemies
        .first()
        .is_none_or(|enemy| enemy.alive);

    const EXPECTED_ALIVE: bool = false;
    assert!(
        alive_of_the_enemy == EXPECTED_ALIVE,
        "the enemy after the explosion should be {EXPECTED_ALIVE}, it is {alive_of_the_enemy}"
    );
}

#[test]
fn scene_assert_that_bomb_limit_of_a_player_stays_on_next_level() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or_default();
    game.level = game_settings.level_at_the_start;
    world_state_game_at_the_start.player.lives = LIVES_OF_THE_PLAYER_WHO_CHOOSES_NEXT_LEVEL;
    world_state_game_at_the_start.player.bomb_limit =
        BOMB_LIMIT_OF_THE_PLAYER_WHO_CHOOSES_NEXT_LEVEL;

    const CURRENT_DOOR_CELL: IVec2 =
        IVec2::new(START_CELL_OF_THE_PLAYER.x + 1, START_CELL_OF_THE_PLAYER.y);
    const CURRENT_DOOR_VISIBLE: bool = true;
    world_state_game_at_the_start.level_grid.door =
        Door::new(CURRENT_DOOR_CELL, CURRENT_DOOR_VISIBLE);
    if !walk_onto_door_and_choose_next_level(
        &mut game,
        game_settings.level_at_the_start,
        LIVES_OF_THE_PLAYER_WHO_CHOOSES_NEXT_LEVEL,
        BOMB_LIMIT_OF_THE_PLAYER_WHO_CHOOSES_NEXT_LEVEL,
    ) {
        return;
    }

    let world_state_game_after_the_switch = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_after_the_switch.is_some(),
        "the world of the test is in the game scene after the switch"
    );
    let Some(world_state_game_after_the_switch) = world_state_game_after_the_switch else {
        return;
    };

    const EXPECTED_BOMB_LIMIT_AFTER_THE_SWITCH: i32 =
        BOMB_LIMIT_OF_THE_PLAYER_WHO_CHOOSES_NEXT_LEVEL;
    assert!(
        world_state_game_after_the_switch.player.bomb_limit == EXPECTED_BOMB_LIMIT_AFTER_THE_SWITCH,
        "the bomb limit of the player at the start of the next level should be {EXPECTED_BOMB_LIMIT_AFTER_THE_SWITCH}, it is {}",
        world_state_game_after_the_switch.player.bomb_limit
    );
}

#[test]
fn scene_assert_that_bomb_limit_of_a_player_stops_at_8() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    world_state_game_world_state.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        reason = "the Odin test sets the bomb limit to BOMB_MAX, which is 8"
    )]
    const CURRENT_BOMB_LIMIT: i32 = BOMB_MAX as i32;
    world_state_game_world_state.player.bomb_limit = CURRENT_BOMB_LIMIT;

    const CURRENT_PICKUP_VISIBLE: bool = true;
    const CURRENT_START_CELL_OF_THE_PLAYER: IVec2 = START_CELL_OF_THE_PLAYER;
    const CURRENT_PICKUP_CELL: IVec2 = IVec2::new(
        CURRENT_START_CELL_OF_THE_PLAYER.x + 1,
        CURRENT_START_CELL_OF_THE_PLAYER.y,
    );
    let pickup = Pickup::new(
        PickupKind::Bomb,
        CURRENT_PICKUP_CELL,
        CURRENT_PICKUP_VISIBLE,
    );
    write_at(
        &mut world_state_game_world_state.level_grid.pickups,
        world_state_game_world_state.level_grid.pickup_count,
        pickup,
    );
    world_state_game_world_state.level_grid.pickup_count += 1;

    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyMoveRight],
        calculate_ticks_of_one_cell_of_player(),
    );

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    const EXPECTED_BOMB_LIMIT: i32 = CURRENT_BOMB_LIMIT;
    assert!(
        world_state_game_at_the_end.player.bomb_limit == EXPECTED_BOMB_LIMIT,
        "the bomb limit of a player at the most bombs who walked onto a bomb pickup should stay {EXPECTED_BOMB_LIMIT}, it is {}",
        world_state_game_at_the_end.player.bomb_limit
    );
}

#[test]
fn scene_assert_that_bomb_lowers_enemies_alive_of_world_when_it_kills_an_enemy() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_PLAYER_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_world_state.player = create_player_in_cell(
        IVec2::new(CURRENT_PLAYER_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;

    let ticks_of_the_test = game_settings.bomb_fuse_ticks;
    game.settings.enemy_idle_ticks = ticks_of_the_test + 1;

    let cell_of_the_bomb =
        calculate_cell_under_collider(world_state_game_world_state.player.collider, TILE_SIZE);
    let cell_of_the_enemy = IVec2::new(cell_of_the_bomb.x + game_settings.blast_tiles, CURRENT_ROW);
    put_an_idle_slime_in_cell_of_the_test(
        world_state_game_world_state,
        cell_of_the_enemy,
        game_settings,
    );
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    let (_cell_of_the_bomb, ticks_since_the_drop) =
        drop_a_bomb_and_walk_down_out_of_its_blast(&mut game);
    let ticks_of_the_rest_of_the_fuse =
        usize::try_from(game_settings.bomb_fuse_ticks).unwrap_or_default() - ticks_since_the_drop;
    run_frames_with_commands(&mut game, &[], ticks_of_the_rest_of_the_fuse);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    const EXPECTED_ENEMIES_ALIVE: i32 = 0;
    assert!(
        world_state_game_at_the_end.enemies_alive == EXPECTED_ENEMIES_ALIVE,
        "the enemies alive of the world should be {EXPECTED_ENEMIES_ALIVE}, it is {}",
        world_state_game_at_the_end.enemies_alive
    );
}

#[test]
fn scene_assert_that_bomb_lowers_enemies_left_when_it_kills_last_enemy() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_PLAYER_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_world_state.player = create_player_in_cell(
        IVec2::new(CURRENT_PLAYER_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;

    let ticks_of_the_test = game_settings.bomb_fuse_ticks;
    game.settings.enemy_idle_ticks = ticks_of_the_test + 1;

    let cell_of_the_bomb =
        calculate_cell_under_collider(world_state_game_world_state.player.collider, TILE_SIZE);
    let cell_of_the_enemy = IVec2::new(cell_of_the_bomb.x + game_settings.blast_tiles, CURRENT_ROW);
    put_an_idle_slime_in_cell_of_the_test(
        world_state_game_world_state,
        cell_of_the_enemy,
        game_settings,
    );
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    let (_cell_of_the_bomb, ticks_since_the_drop) =
        drop_a_bomb_and_walk_down_out_of_its_blast(&mut game);
    let ticks_of_the_rest_of_the_fuse =
        usize::try_from(game_settings.bomb_fuse_ticks).unwrap_or_default() - ticks_since_the_drop;
    run_frames_with_commands(&mut game, &[], ticks_of_the_rest_of_the_fuse);

    assert!(
        read_world_state_of_game(game.current_scene.as_ref()).is_some(),
        "the world of the test is in the game scene after the last step"
    );

    const EXPECTED_ENEMIES_LEFT: i32 = 0;
    assert!(
        game.enemies_left == EXPECTED_ENEMIES_LEFT,
        "the enemies left of the game state should be {EXPECTED_ENEMIES_LEFT}, it is {}",
        game.enemies_left
    );
}

#[test]
fn scene_assert_that_bomb_pickup_is_gone_after_player_takes_it() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    world_state_game_world_state.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    const CURRENT_START_CELL_OF_THE_PLAYER: IVec2 = START_CELL_OF_THE_PLAYER;
    const CURRENT_PICKUP_CELL: IVec2 = IVec2::new(
        CURRENT_START_CELL_OF_THE_PLAYER.x + 1,
        CURRENT_START_CELL_OF_THE_PLAYER.y,
    );
    let wall = Wall::new(CURRENT_PICKUP_CELL, true);
    write_at(
        &mut world_state_game_world_state.level_grid.walls_destructible,
        world_state_game_world_state
            .level_grid
            .wall_destructible_count,
        wall,
    );
    world_state_game_world_state
        .level_grid
        .wall_destructible_count += 1;

    const CURRENT_PICKUP_VISIBLE: bool = false;
    let pickup = Pickup::new(
        PickupKind::Bomb,
        CURRENT_PICKUP_CELL,
        CURRENT_PICKUP_VISIBLE,
    );
    write_at(
        &mut world_state_game_world_state.level_grid.pickups,
        world_state_game_world_state.level_grid.pickup_count,
        pickup,
    );
    world_state_game_world_state.level_grid.pickup_count += 1;

    let cell_of_the_bomb = IVec2::new(
        CURRENT_PICKUP_CELL.x + game_settings.blast_tiles,
        CURRENT_PICKUP_CELL.y,
    );

    const CURRENT_FUSE_TICK: i32 = 1;
    let bomb = Bomb::new(cell_of_the_bomb, CURRENT_FUSE_TICK, true);
    write_at(
        &mut world_state_game_world_state.bombs,
        world_state_game_world_state.bomb_count,
        bomb,
    );
    world_state_game_world_state.bomb_count += 1;

    const CURRENT_STEPS_UNTIL_THE_BLAST: usize = CURRENT_FUSE_TICK as usize;
    run_frames_with_commands(&mut game, &[], CURRENT_STEPS_UNTIL_THE_BLAST);
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyMoveRight],
        calculate_ticks_of_one_cell_of_player(),
    );

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    const EXPECTED_PICKUP_COUNT: usize = 0;
    assert!(
        world_state_game_at_the_end.level_grid.pickup_count == EXPECTED_PICKUP_COUNT,
        "the pickups of the world after the player took the bomb pickup should be {EXPECTED_PICKUP_COUNT}, they are {}",
        world_state_game_at_the_end.level_grid.pickup_count
    );
}

#[test]
fn scene_assert_that_bomb_spares_enemy_outside_its_blast() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    world_state_game_world_state.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();
    let ticks_from_the_drop = usize::try_from(game_settings.bomb_fuse_ticks).unwrap_or_default();
    game.settings.enemy_idle_ticks = i32::try_from(ticks_from_the_drop).unwrap_or_default() + 1;

    let cell_of_the_bomb =
        calculate_cell_under_collider(world_state_game_world_state.player.collider, TILE_SIZE);
    let blast_tiles = game_settings.blast_tiles;
    let cells_of_the_enemies = [
        IVec2::new(cell_of_the_bomb.x + 1, cell_of_the_bomb.y),
        IVec2::new(cell_of_the_bomb.x + blast_tiles, cell_of_the_bomb.y),
        IVec2::new(cell_of_the_bomb.x + blast_tiles + 1, cell_of_the_bomb.y),
    ];
    for cell in cells_of_the_enemies {
        put_an_idle_slime_in_cell_of_the_test(world_state_game_world_state, cell, game_settings);
    }

    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    let (_cell_of_the_bomb, ticks_since_the_drop) =
        drop_a_bomb_and_walk_down_out_of_its_blast(&mut game);
    run_frames_with_commands(&mut game, &[], ticks_from_the_drop - ticks_since_the_drop);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    const CURRENT_INDEX_OF_THE_ENEMY_OUTSIDE_THE_BLAST: usize = 2;
    let alive_outside_the_blast = world_state_game_at_the_end
        .enemies
        .get(CURRENT_INDEX_OF_THE_ENEMY_OUTSIDE_THE_BLAST)
        .map_or_default(|enemy| enemy.alive);

    const EXPECTED_ALIVE_OUTSIDE_THE_BLAST: bool = true;
    assert!(
        alive_outside_the_blast == EXPECTED_ALIVE_OUTSIDE_THE_BLAST,
        "that the enemy one cell past the end of the blast is alive after the explosion should be {EXPECTED_ALIVE_OUTSIDE_THE_BLAST}, it is {alive_outside_the_blast}"
    );
}

#[test]
fn scene_assert_that_bomb_that_kills_last_enemy_does_not_request_quit() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_PLAYER_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_world_state.player = create_player_in_cell(
        IVec2::new(CURRENT_PLAYER_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;

    let ticks_of_the_test = game_settings.bomb_fuse_ticks;
    game.settings.enemy_idle_ticks = ticks_of_the_test + 1;

    let cell_of_the_bomb =
        calculate_cell_under_collider(world_state_game_world_state.player.collider, TILE_SIZE);
    let cell_of_the_enemy = IVec2::new(cell_of_the_bomb.x + game_settings.blast_tiles, CURRENT_ROW);
    put_an_idle_slime_in_cell_of_the_test(
        world_state_game_world_state,
        cell_of_the_enemy,
        game_settings,
    );
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    let (_cell_of_the_bomb, ticks_since_the_drop) =
        drop_a_bomb_and_walk_down_out_of_its_blast(&mut game);
    let ticks_of_the_rest_of_the_fuse =
        usize::try_from(game_settings.bomb_fuse_ticks).unwrap_or_default() - ticks_since_the_drop;
    run_frames_with_commands(&mut game, &[], ticks_of_the_rest_of_the_fuse);

    assert!(
        read_world_state_of_game(game.current_scene.as_ref()).is_some(),
        "the world of the test is in the game scene after the last step"
    );

    const EXPECTED_QUIT_REQUESTED: bool = false;
    assert!(
        game.quit_requested == EXPECTED_QUIT_REQUESTED,
        "the quit requested of the game state should be {EXPECTED_QUIT_REQUESTED}, it is {}",
        game.quit_requested
    );
}

/// Returns whether a point lies in a float rect, its edges included, as `SDL_PointInRectFloat`
/// does in the Odin test.
#[must_use]
fn is_point_in_rect_float(point: Vec2, rect: FRect) -> bool {
    point.x >= rect.x
        && point.x <= rect.x + rect.w
        && point.y >= rect.y
        && point.y <= rect.y + rect.h
}

#[test]
fn scene_assert_that_camera_follows_player_when_level_does_not_fit_screen() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or_default();

    const CURRENT_TICKS_STANDING_ON_THE_START_CELL: usize =
        TICKS_PER_SECOND.unsigned_abs() as usize;
    run_frames_with_commands(&mut game, &[], CURRENT_TICKS_STANDING_ON_THE_START_CELL);

    const CURRENT_TILES_WALKED_DOWN: usize = 5;
    let ticks_walking = CURRENT_TILES_WALKED_DOWN * calculate_ticks_of_one_cell_of_player();
    run_frames_with_commands(&mut game, &[InputCommand::KeyMoveDown], ticks_walking);

    const CURRENT_TICKS_STANDING: usize = TICKS_PER_SECOND.unsigned_abs() as usize;
    run_frames_with_commands(&mut game, &[], CURRENT_TICKS_STANDING);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let render_configuration =
        create_render_configuration_of_dimpact_chill_game([FontDescription::default(); FONT_COUNT]);
    let view_of_the_camera =
        calculate_screen_rect_in_world(game.camera, render_configuration.projection_size);
    assert!(
        view_of_the_camera.is_some(),
        "the camera that follows the player should show a world rect"
    );
    let Some(view_of_the_camera) = view_of_the_camera else {
        return;
    };

    let center_of_the_collider =
        calculate_center_collider(world_state_game_at_the_end.player.collider);
    let center_of_the_player = convert_irect_to_frect(
        IRect::new(center_of_the_collider.x, center_of_the_collider.y, 0, 0),
        METER / PIXELS_PER_METER,
    );
    let place_of_the_player = Vec2::new(center_of_the_player.x, center_of_the_player.y);
    let the_player_is_in_the_view = is_point_in_rect_float(
        place_of_the_player,
        convert_irect_to_frect(view_of_the_camera, 1),
    );

    const EXPECTED_THE_PLAYER_IS_IN_THE_VIEW: bool = true;
    assert!(
        the_player_is_in_the_view == EXPECTED_THE_PLAYER_IS_IN_THE_VIEW,
        "that the player at {place_of_the_player} stands in the view {view_of_the_camera:?} of the camera should be {EXPECTED_THE_PLAYER_IS_IN_THE_VIEW}, it is {the_player_is_in_the_view}"
    );
}

#[test]
fn scene_assert_that_camera_moves_down_with_player_who_walks_down() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or_default();

    const CURRENT_TICKS_STANDING_ON_THE_START_CELL: usize =
        TICKS_PER_SECOND.unsigned_abs() as usize;
    run_frames_with_commands(&mut game, &[], CURRENT_TICKS_STANDING_ON_THE_START_CELL);
    let camera_at_the_start = game.camera;

    const CURRENT_TILES_WALKED_DOWN: usize = 5;
    let ticks_walking = CURRENT_TILES_WALKED_DOWN * calculate_ticks_of_one_cell_of_player();
    run_frames_with_commands(&mut game, &[InputCommand::KeyMoveDown], ticks_walking);

    const CURRENT_TICKS_STANDING: usize = TICKS_PER_SECOND.unsigned_abs() as usize;
    run_frames_with_commands(&mut game, &[], CURRENT_TICKS_STANDING);

    assert!(
        read_world_state_of_game(game.current_scene.as_ref()).is_some(),
        "the world of the test is in the game scene after the last step"
    );

    let the_camera_moved_down = game.camera.corner.y > camera_at_the_start.corner.y;

    const EXPECTED_THE_CAMERA_MOVED_DOWN: bool = true;
    assert!(
        the_camera_moved_down == EXPECTED_THE_CAMERA_MOVED_DOWN,
        "that the camera moved down from {} with the player should be {EXPECTED_THE_CAMERA_MOVED_DOWN}, it stands at {}",
        camera_at_the_start.corner.y,
        game.camera.corner.y
    );
}

#[test]
fn scene_assert_that_camera_that_follows_player_keeps_its_zoom_while_debug_view_zooms() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    game.debug_enabled = false;

    run_a_frame_with_debug_interface(&mut game, true, 0, IVec2::new(0, 0));

    const CURRENT_WHEEL_NOTCHES: i32 = 2;
    run_a_frame_with_debug_interface(&mut game, false, CURRENT_WHEEL_NOTCHES, IVec2::new(0, 0));

    const CURRENT_DRAG: IVec2 = IVec2::new(20, 10);
    run_a_frame_with_debug_interface(&mut game, false, 0, CURRENT_DRAG);
    run_a_frame_with_debug_interface(&mut game, true, 0, IVec2::new(0, 0));

    const EXPECTED_ZOOM: f32 = 1.2;
    assert!(
        game.camera.zoom_factor == EXPECTED_ZOOM,
        "the camera that follows the player should keep the start zoom {EXPECTED_ZOOM} while the wheel zooms the debug view, it has {}",
        game.camera.zoom_factor
    );
}

#[test]
fn scene_assert_that_continue_in_quit_question_closes_quit_question() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_at_the_start.player = create_player_in_cell(
        IVec2::new(CURRENT_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );

    const CURRENT_STEPS_PRESSING_ESCAPE: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::QuitRequested],
        CURRENT_STEPS_PRESSING_ESCAPE,
    );

    const CURRENT_STEPS_CHOOSING_CONTINUE: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyChoose],
        CURRENT_STEPS_CHOOSING_CONTINUE,
    );

    const CURRENT_TICKS_WALKING: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyMoveRight],
        CURRENT_TICKS_WALKING,
    );

    assert!(
        read_world_state_of_game(game.current_scene.as_ref()).is_some(),
        "the world of the test is in the game scene after the last step"
    );

    const EXPECTED_PAUSE: PauseKind = PauseKind::None;
    assert!(
        game.pause == EXPECTED_PAUSE,
        "the pause of the game, which shows the quit question, after the player chose continue should be {EXPECTED_PAUSE:?}, it is {:?}",
        game.pause
    );
}

#[test]
fn scene_assert_that_continue_in_quit_question_lets_world_move_again() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_at_the_start.player = create_player_in_cell(
        IVec2::new(CURRENT_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );

    const CURRENT_STEPS_PRESSING_ESCAPE: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::QuitRequested],
        CURRENT_STEPS_PRESSING_ESCAPE,
    );

    const CURRENT_STEPS_CHOOSING_CONTINUE: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyChoose],
        CURRENT_STEPS_CHOOSING_CONTINUE,
    );

    const CURRENT_TICKS_WALKING: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyMoveRight],
        CURRENT_TICKS_WALKING,
    );

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const CURRENT_X_AT_THE_START: i32 = 18 * METER / 100;
    let expected_x = CURRENT_X_AT_THE_START
        + calculate_distance_per_tick(SETTINGS_AT_START.player_max_speed_meters_per_second);
    assert!(
        world_state_game.player.collider.x == expected_x,
        "the x of the player that walked one step after the quit question closed should be {expected_x}, it is {}",
        world_state_game.player.collider.x
    );
}

#[test]
fn scene_assert_that_continue_in_quit_question_unpauses_world() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_at_the_start.player = create_player_in_cell(
        IVec2::new(CURRENT_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );

    const CURRENT_STEPS_PRESSING_ESCAPE: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::QuitRequested],
        CURRENT_STEPS_PRESSING_ESCAPE,
    );

    const CURRENT_STEPS_CHOOSING_CONTINUE: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyChoose],
        CURRENT_STEPS_CHOOSING_CONTINUE,
    );

    const CURRENT_TICKS_WALKING: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyMoveRight],
        CURRENT_TICKS_WALKING,
    );

    assert!(
        read_world_state_of_game(game.current_scene.as_ref()).is_some(),
        "the world of the test is in the game scene after the last step"
    );

    const EXPECTED_PAUSE: PauseKind = PauseKind::None;
    assert!(
        game.pause == EXPECTED_PAUSE,
        "the pause of the world after the player chose continue should be {EXPECTED_PAUSE:?}, it is {:?}",
        game.pause
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn scene_assert_that_death_sounds_of_a_necromancer_and_a_slime_play_together_when_one_blast_kills_both()
 {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_PLAYER_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_world_state.player = create_player_in_cell(
        IVec2::new(CURRENT_PLAYER_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or(0);
    let ticks_of_the_test = game_settings.bomb_fuse_ticks;
    game.settings.enemy_idle_ticks = ticks_of_the_test + 1;

    let cell_of_the_bomb =
        calculate_cell_under_collider(world_state_game_world_state.player.collider, TILE_SIZE);
    let cells_and_kinds_of_the_enemies = [
        (
            IVec2::new(cell_of_the_bomb.x + 1, CURRENT_ROW),
            EnemyKind::Slime,
        ),
        (
            IVec2::new(cell_of_the_bomb.x + game_settings.blast_tiles, CURRENT_ROW),
            EnemyKind::Necromancer,
        ),
    ];
    for (cell, kind) in cells_and_kinds_of_the_enemies {
        let enemy_collider =
            calculate_collider_of_size_in_cell(cell, game_settings.enemy_size, TILE_SIZE);
        let enemy = Enemy::new(
            kind,
            enemy_collider,
            IVec2::new(0, 0),
            true,
            0,
            EnemyStateKind::Idle,
            0,
            0,
            cell,
            game_settings.enemy_max_speed_meters_per_second,
            game_settings.enemy_hits_to_die,
            game_settings.necromancer_spawn_ticks,
        );
        write_at(
            &mut world_state_game_world_state.enemies,
            world_state_game_world_state.enemy_count,
            enemy,
        );
        world_state_game_world_state.enemy_count += 1;
    }

    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or(0);

    let (_cell_of_the_dropped_bomb, ticks_since_the_drop) =
        drop_a_bomb_and_walk_down_out_of_its_blast(&mut game);
    let ticks_of_the_rest_of_the_fuse =
        usize::try_from(game_settings.bomb_fuse_ticks).unwrap_or(0) - ticks_since_the_drop;
    run_frames_with_commands(&mut game, &[], ticks_of_the_rest_of_the_fuse);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    assert!(
        world_state_game_at_the_end.enemies_alive == 0,
        "the one blast of the test kills the slime and the necromancer"
    );

    const EXPECTED_DEATH_SOUNDS: [SoundKind; 2] =
        [SoundKind::EnemyDeath, SoundKind::NecromancerDeath];
    assert!(
        EXPECTED_DEATH_SOUNDS
            .iter()
            .all(|sound_kind| is_sound_to_play(&game.sounds, *sound_kind)),
        "the sounds to play after one blast killed a slime and a necromancer should hold {EXPECTED_DEATH_SOUNDS:?}, they are {:?}",
        game.sounds
            .iter()
            .map(|sound| sound.to_play)
            .collect::<Vec<bool>>()
    );
}

#[test]
fn scene_assert_that_door_of_next_level_is_hidden_at_its_start() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);
    game.level = game_settings.level_at_the_start;
    world_state_game_at_the_start.player.lives = game_settings.lives_at_the_start;
    world_state_game_at_the_start.player.bomb_limit = game_settings.bombs_lit_at_a_time;

    const CURRENT_DOOR_CELL: IVec2 =
        IVec2::new(START_CELL_OF_THE_PLAYER.x + 1, START_CELL_OF_THE_PLAYER.y);
    const CURRENT_DOOR_VISIBLE: bool = true;
    world_state_game_at_the_start.level_grid.door =
        Door::new(CURRENT_DOOR_CELL, CURRENT_DOOR_VISIBLE);
    if !walk_onto_door_and_choose_next_level(
        &mut game,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.bombs_lit_at_a_time,
    ) {
        return;
    }

    let world_state_game_after_the_switch = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_after_the_switch.is_some(),
        "the world of the test is in the game scene after the switch"
    );
    let Some(world_state_game_after_the_switch) = world_state_game_after_the_switch else {
        return;
    };

    const EXPECTED_DOOR_VISIBLE_AFTER_THE_SWITCH: bool = false;
    assert!(
        world_state_game_after_the_switch.level_grid.door.visible
            == EXPECTED_DOOR_VISIBLE_AFTER_THE_SWITCH,
        "that the door of the next level is visible at its start should be {EXPECTED_DOOR_VISIBLE_AFTER_THE_SWITCH}, it is {}",
        world_state_game_after_the_switch.level_grid.door.visible
    );
}

#[test]
fn scene_assert_that_door_shows_after_last_enemy_died() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_PLAYER_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_world_state.player = create_player_in_cell(
        IVec2::new(CURRENT_PLAYER_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;

    let ticks_of_the_test = game_settings.bomb_fuse_ticks;
    game.settings.enemy_idle_ticks = ticks_of_the_test + 1;

    let cell_of_the_bomb =
        calculate_cell_under_collider(world_state_game_world_state.player.collider, TILE_SIZE);
    let cell_of_the_enemy = IVec2::new(cell_of_the_bomb.x + game_settings.blast_tiles, CURRENT_ROW);
    let enemy_collider =
        calculate_collider_of_size_in_cell(cell_of_the_enemy, game_settings.enemy_size, TILE_SIZE);
    let enemy = Enemy::new(
        EnemyKind::Slime,
        enemy_collider,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Idle,
        0,
        0,
        cell_of_the_enemy,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_hits_to_die,
        game_settings.necromancer_spawn_ticks,
    );
    write_at(
        &mut world_state_game_world_state.enemies,
        world_state_game_world_state.enemy_count,
        enemy,
    );
    world_state_game_world_state.enemy_count += 1;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or(0);

    let (_cell_of_the_dropped_bomb, ticks_since_the_drop) =
        drop_a_bomb_and_walk_down_out_of_its_blast(&mut game);
    let ticks_of_the_rest_of_the_fuse =
        usize::try_from(game_settings.bomb_fuse_ticks).unwrap_or(0) - ticks_since_the_drop;
    run_frames_with_commands(&mut game, &[], ticks_of_the_rest_of_the_fuse);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    const EXPECTED_DOOR_VISIBLE: bool = true;
    assert!(
        world_state_game_at_the_end.level_grid.door.visible == EXPECTED_DOOR_VISIBLE,
        "that the door is visible after the last enemy died should be {EXPECTED_DOOR_VISIBLE}, it is {}",
        world_state_game_at_the_end.level_grid.door.visible
    );
}

#[test]
fn scene_assert_that_enemies_left_after_blast_count_only_enemy_outside_it() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    world_state_game_world_state.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or(0);
    let ticks_from_the_drop = usize::try_from(game_settings.bomb_fuse_ticks).unwrap_or(0);
    game.settings.enemy_idle_ticks = i32::try_from(ticks_from_the_drop).unwrap_or(0) + 1;

    let cell_of_the_bomb =
        calculate_cell_under_collider(world_state_game_world_state.player.collider, TILE_SIZE);
    let blast_tiles = game_settings.blast_tiles;
    let cells_of_the_enemies = [
        IVec2::new(cell_of_the_bomb.x + 1, cell_of_the_bomb.y),
        IVec2::new(cell_of_the_bomb.x + blast_tiles, cell_of_the_bomb.y),
        IVec2::new(cell_of_the_bomb.x + blast_tiles + 1, cell_of_the_bomb.y),
    ];
    for cell in cells_of_the_enemies {
        let collider_of_the_enemy =
            calculate_collider_of_size_in_cell(cell, game_settings.enemy_size, TILE_SIZE);
        let enemy = Enemy::new(
            EnemyKind::Slime,
            collider_of_the_enemy,
            IVec2::new(0, 0),
            true,
            0,
            EnemyStateKind::Idle,
            0,
            0,
            cell,
            game_settings.enemy_max_speed_meters_per_second,
            game_settings.enemy_hits_to_die,
            game_settings.necromancer_spawn_ticks,
        );
        write_at(
            &mut world_state_game_world_state.enemies,
            world_state_game_world_state.enemy_count,
            enemy,
        );
        world_state_game_world_state.enemy_count += 1;
    }

    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or(0);

    let (_cell_of_the_dropped_bomb, ticks_since_the_drop) =
        drop_a_bomb_and_walk_down_out_of_its_blast(&mut game);
    run_frames_with_commands(&mut game, &[], ticks_from_the_drop - ticks_since_the_drop);

    assert!(
        read_world_state_of_game(game.current_scene.as_ref()).is_some(),
        "the world of the test is in the game scene after the last step"
    );

    const EXPECTED_ENEMIES_LEFT: i32 = 1;
    assert!(
        game.enemies_left == EXPECTED_ENEMIES_LEFT,
        "the enemies left of the game state after the explosion should be {EXPECTED_ENEMIES_LEFT}, they are {}",
        game.enemies_left
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn scene_assert_that_enemy_keeps_its_path_step_through_a_pause() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);

    const CURRENT_ENEMY_CELL: IVec2 = IVec2::new(7, 1);
    let irect =
        calculate_collider_of_size_in_cell(CURRENT_ENEMY_CELL, game.settings.enemy_size, TILE_SIZE);

    const CURRENT_PATH_STEP: usize = 0;
    const CURRENT_STATE_TICK: i32 = 0;
    let enemy = Enemy::new(
        EnemyKind::Slime,
        irect,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Moving,
        CURRENT_STATE_TICK,
        CURRENT_PATH_STEP,
        CURRENT_ENEMY_CELL,
        game.settings.enemy_max_speed_meters_per_second,
        game.settings.enemy_hits_to_die,
        game.settings.necromancer_spawn_ticks,
    );
    let index_of_the_enemy = world_state_game_at_the_start.enemy_count;
    write_at(
        &mut world_state_game_at_the_start.enemies,
        index_of_the_enemy,
        enemy,
    );

    const CURRENT_PATH: [IVec2; 4] = [
        IVec2::new(CURRENT_ENEMY_CELL.x + 1, CURRENT_ENEMY_CELL.y),
        IVec2::new(CURRENT_ENEMY_CELL.x + 2, CURRENT_ENEMY_CELL.y),
        IVec2::new(CURRENT_ENEMY_CELL.x + 3, CURRENT_ENEMY_CELL.y),
        IVec2::new(CURRENT_ENEMY_CELL.x + 4, CURRENT_ENEMY_CELL.y),
    ];
    if let Some(path) = world_state_game_at_the_start
        .enemies
        .get_mut(index_of_the_enemy)
        .map(|enemy| &mut enemy.path)
    {
        for (cell_of_the_path, cell) in path.iter_mut().zip(CURRENT_PATH) {
            *cell_of_the_path = cell;
        }
    }

    if let Some(enemy) = world_state_game_at_the_start
        .enemies
        .get_mut(index_of_the_enemy)
    {
        enemy.path_length = CURRENT_PATH.len();
    }
    world_state_game_at_the_start.enemy_count += 1;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);

    const CURRENT_TICKS_WALKING_BEFORE_THE_TEST: usize =
        TICKS_PER_SECOND.unsigned_abs() as usize / 2;
    run_frames_with_commands(&mut game, &[], CURRENT_TICKS_WALKING_BEFORE_THE_TEST);

    const CURRENT_STEPS_PRESSING_P: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::RequestPauseOnOff],
        CURRENT_STEPS_PRESSING_P,
    );

    const CURRENT_STEPS_WHILE_PAUSED: usize = TICKS_PER_SECOND.unsigned_abs() as usize;
    run_frames_with_commands(&mut game, &[], CURRENT_STEPS_WHILE_PAUSED);
    run_frames_with_commands(
        &mut game,
        &[InputCommand::RequestPauseOnOff],
        CURRENT_STEPS_PRESSING_P,
    );

    const CURRENT_TICKS_AFTER_THE_PAUSE: usize = TICKS_PER_SECOND.unsigned_abs() as usize / 4;
    run_frames_with_commands(&mut game, &[], CURRENT_TICKS_AFTER_THE_PAUSE);

    let ticks_walking = CURRENT_TICKS_WALKING_BEFORE_THE_TEST
        + CURRENT_STEPS_PRESSING_P
        + CURRENT_TICKS_AFTER_THE_PAUSE;

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let path_step_of_the_enemy = world_state_game
        .enemies
        .first()
        .map_or_default(|enemy| enemy.path_step);

    const EXPECTED_PATH_STEP: usize = 1;
    assert!(
        path_step_of_the_enemy == EXPECTED_PATH_STEP,
        "the path step of the enemy should be {EXPECTED_PATH_STEP} after the pause as after {ticks_walking} ticks without a pause, it is {path_step_of_the_enemy}"
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn scene_assert_that_enemy_killed_by_blast_takes_no_life() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const CURRENT_CELL_OF_THE_PLAYER: IVec2 = IVec2::new(1, 1);
    world_state_game.player = create_player_in_cell(
        CURRENT_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game.level_grid.wall_solid_count = 0;
    world_state_game.level_grid.wall_destructible_count = 0;
    world_state_game.enemy_count = 0;
    world_state_game.level_grid.pickup_count = 0;
    world_state_game.enemies_alive = i32::try_from(world_state_game.enemy_count).unwrap_or(0);

    const CURRENT_CELL_OF_THE_ENEMY: IVec2 = IVec2::new(2, 1);
    const CURRENT_COLLIDER_OF_THE_ENEMY: IRect = IRect {
        x: 25 * METER / 100 + 1,
        y: 17 * METER / 100,
        w: 14 * METER / 100,
        h: 14 * METER / 100,
    };
    write_at(
        &mut world_state_game.enemies,
        0,
        Enemy::new(
            EnemyKind::Slime,
            CURRENT_COLLIDER_OF_THE_ENEMY,
            IVec2::new(0, 0),
            true,
            0,
            EnemyStateKind::Idle,
            0,
            0,
            CURRENT_CELL_OF_THE_ENEMY,
            game.settings.enemy_max_speed_meters_per_second,
            game.settings.enemy_hits_to_die,
            game.settings.necromancer_spawn_ticks,
        ),
    );
    world_state_game.enemy_count = 1;

    const CURRENT_CELL_OF_THE_BOMB: IVec2 = IVec2::new(4, 1);
    const CURRENT_FUSE_TICKS_LEFT: i32 = 1;
    write_at(
        &mut world_state_game.bombs,
        0,
        Bomb::new(CURRENT_CELL_OF_THE_BOMB, CURRENT_FUSE_TICKS_LEFT, true),
    );
    world_state_game.bomb_count = 1;
    world_state_game.enemies_alive = i32::try_from(world_state_game.enemy_count).unwrap_or(0);
    let lives_before_the_blast = world_state_game.player.lives;

    let cell_under_the_enemy =
        calculate_cell_under_collider(CURRENT_COLLIDER_OF_THE_ENEMY, TILE_SIZE);
    assert!(
        cell_under_the_enemy == CURRENT_CELL_OF_THE_ENEMY,
        "the enemy shifted toward the player stands on its own cell {CURRENT_CELL_OF_THE_ENEMY}, it stands on {cell_under_the_enemy}"
    );

    let the_enemy_touches_the_player = check_collision_recs(
        CURRENT_COLLIDER_OF_THE_ENEMY,
        world_state_game.player.collider,
    );
    assert!(
        the_enemy_touches_the_player,
        "the enemy on the cell {CURRENT_CELL_OF_THE_ENEMY} touches the player on the cell {CURRENT_CELL_OF_THE_PLAYER} before the blast: {the_enemy_touches_the_player}"
    );

    const CURRENT_TICKS: usize = 1;
    run_frames_with_commands(&mut game, &[], CURRENT_TICKS);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let the_enemy_is_alive_after_the_blast = world_state_game_at_the_end
        .enemies
        .first()
        .map_or_default(|enemy| enemy.alive);
    assert!(
        !the_enemy_is_alive_after_the_blast,
        "the blast of the bomb at {CURRENT_CELL_OF_THE_BOMB} kills the enemy that touches the player in the same tick, the enemy is alive: {the_enemy_is_alive_after_the_blast}"
    );

    let lives_after_the_blast = world_state_game_at_the_end.player.lives;
    assert!(
        lives_after_the_blast == lives_before_the_blast,
        "the lives of the player outside the blast whom an enemy touches as the blast kills it should stay {lives_before_the_blast}, they are {lives_after_the_blast}"
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn scene_assert_that_enemy_moves_again_after_pause() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);

    const CURRENT_ENEMY_CELL: IVec2 = IVec2::new(7, 1);
    let irect =
        calculate_collider_of_size_in_cell(CURRENT_ENEMY_CELL, game.settings.enemy_size, TILE_SIZE);

    const CURRENT_PATH_STEP: usize = 0;
    const CURRENT_STATE_TICK: i32 = 0;
    let enemy = Enemy::new(
        EnemyKind::Slime,
        irect,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Moving,
        CURRENT_STATE_TICK,
        CURRENT_PATH_STEP,
        CURRENT_ENEMY_CELL,
        game.settings.enemy_max_speed_meters_per_second,
        game.settings.enemy_hits_to_die,
        game.settings.necromancer_spawn_ticks,
    );
    let index_of_the_enemy = world_state_game_at_the_start.enemy_count;
    write_at(
        &mut world_state_game_at_the_start.enemies,
        index_of_the_enemy,
        enemy,
    );

    const CURRENT_PATH: [IVec2; 4] = [
        IVec2::new(CURRENT_ENEMY_CELL.x + 1, CURRENT_ENEMY_CELL.y),
        IVec2::new(CURRENT_ENEMY_CELL.x + 2, CURRENT_ENEMY_CELL.y),
        IVec2::new(CURRENT_ENEMY_CELL.x + 3, CURRENT_ENEMY_CELL.y),
        IVec2::new(CURRENT_ENEMY_CELL.x + 4, CURRENT_ENEMY_CELL.y),
    ];
    if let Some(path) = world_state_game_at_the_start
        .enemies
        .get_mut(index_of_the_enemy)
        .map(|enemy| &mut enemy.path)
    {
        for (cell_of_the_path, cell) in path.iter_mut().zip(CURRENT_PATH) {
            *cell_of_the_path = cell;
        }
    }

    if let Some(enemy) = world_state_game_at_the_start
        .enemies
        .get_mut(index_of_the_enemy)
    {
        enemy.path_length = CURRENT_PATH.len();
    }
    world_state_game_at_the_start.enemy_count += 1;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);

    const CURRENT_TICKS_WALKING_BEFORE_THE_TEST: usize =
        TICKS_PER_SECOND.unsigned_abs() as usize / 2;
    run_frames_with_commands(&mut game, &[], CURRENT_TICKS_WALKING_BEFORE_THE_TEST);

    const CURRENT_STEPS_PRESSING_P: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::RequestPauseOnOff],
        CURRENT_STEPS_PRESSING_P,
    );

    const CURRENT_STEPS_WHILE_PAUSED: usize = TICKS_PER_SECOND.unsigned_abs() as usize;
    run_frames_with_commands(&mut game, &[], CURRENT_STEPS_WHILE_PAUSED);
    run_frames_with_commands(
        &mut game,
        &[InputCommand::RequestPauseOnOff],
        CURRENT_STEPS_PRESSING_P,
    );

    const CURRENT_TICKS_AFTER_THE_PAUSE: usize = TICKS_PER_SECOND.unsigned_abs() as usize / 4;
    run_frames_with_commands(&mut game, &[], CURRENT_TICKS_AFTER_THE_PAUSE);

    let ticks_walking = CURRENT_TICKS_WALKING_BEFORE_THE_TEST
        + CURRENT_STEPS_PRESSING_P
        + CURRENT_TICKS_AFTER_THE_PAUSE;

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let ticks_after_the_cell_8 =
        i32::try_from(ticks_walking - calculate_ticks_of_one_cell_of_enemy()).unwrap_or(0);
    let distance_per_tick =
        calculate_distance_per_tick(SETTINGS_AT_START.enemy_max_speed_meters_per_second);

    const CURRENT_X_ON_THE_CELL_8: i32 = 129 * METER / 100;
    let expected_collider = IRect::new(
        CURRENT_X_ON_THE_CELL_8 + ticks_after_the_cell_8 * distance_per_tick,
        17 * METER / 100,
        14 * METER / 100,
        14 * METER / 100,
    );
    let collider_of_the_enemy = world_state_game
        .enemies
        .first()
        .map_or_default(|enemy| enemy.collider);
    assert!(
        collider_of_the_enemy == expected_collider,
        "the collider of the enemy that walks right on its path should be {expected_collider:?} after the pause as after {ticks_walking} ticks without a pause, it is {collider_of_the_enemy:?}"
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn scene_assert_that_enemy_stands_still_while_lose_screen_shows() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    world_state_game_world_state.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or(0);

    const CURRENT_ENEMY_CELL: IVec2 = IVec2::new(9, 1);
    let collider_of_the_enemy =
        calculate_collider_of_size_in_cell(CURRENT_ENEMY_CELL, game_settings.enemy_size, TILE_SIZE);

    const CURRENT_PATH_STEP: usize = 0;
    const CURRENT_STATE_TICK: i32 = 0;
    let enemy = Enemy::new(
        EnemyKind::Slime,
        collider_of_the_enemy,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Moving,
        CURRENT_STATE_TICK,
        CURRENT_PATH_STEP,
        CURRENT_ENEMY_CELL,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_hits_to_die,
        game_settings.necromancer_spawn_ticks,
    );
    write_at(&mut world_state_game_world_state.enemies, 0, enemy);

    const CURRENT_PATH: [IVec2; 2] = [
        IVec2::new(CURRENT_ENEMY_CELL.x + 1, CURRENT_ENEMY_CELL.y),
        IVec2::new(CURRENT_ENEMY_CELL.x + 2, CURRENT_ENEMY_CELL.y),
    ];
    if let Some(path) = world_state_game_world_state
        .enemies
        .first_mut()
        .map(|enemy| &mut enemy.path)
    {
        for (cell_of_the_path, cell) in path.iter_mut().zip(CURRENT_PATH) {
            *cell_of_the_path = cell;
        }
    }

    if let Some(enemy) = world_state_game_world_state.enemies.first_mut() {
        enemy.path_length = CURRENT_PATH.len();
    }
    world_state_game_world_state.enemy_count = 1;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or(0);

    const CURRENT_LIVES_OF_THE_PLAYER: i32 = 0;
    world_state_game_world_state.player.lives = CURRENT_LIVES_OF_THE_PLAYER;

    const CURRENT_TICKS_OF_THE_LEVEL: i32 = 100;
    world_state_game_world_state.ticks_of_the_level = CURRENT_TICKS_OF_THE_LEVEL;

    const CURRENT_LEVEL_OUTCOME: LevelOutcomeKind = LevelOutcomeKind::Lost;
    game.level_outcome = CURRENT_LEVEL_OUTCOME;

    const CURRENT_STEPS_WHILE_THE_LOSE_SCREEN_SHOWS: usize =
        TICKS_PER_SECOND.unsigned_abs() as usize;
    run_frames_with_commands(&mut game, &[], CURRENT_STEPS_WHILE_THE_LOSE_SCREEN_SHOWS);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene while the lose screen shows"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let collider_of_the_enemy_at_the_end = world_state_game_at_the_end
        .enemies
        .first()
        .map_or_default(|enemy| enemy.collider);

    const EXPECTED_COLLIDER_OF_THE_ENEMY: IRect = IRect {
        x: 145 * METER / 100,
        y: 17 * METER / 100,
        w: 14 * METER / 100,
        h: 14 * METER / 100,
    };
    assert!(
        collider_of_the_enemy_at_the_end == EXPECTED_COLLIDER_OF_THE_ENEMY,
        "the collider of the enemy that walks its path should still be {EXPECTED_COLLIDER_OF_THE_ENEMY:?} after a second of steps on the lose screen, it is {collider_of_the_enemy_at_the_end:?}"
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn scene_assert_that_enemy_stands_still_while_paused() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);

    const CURRENT_ENEMY_CELL: IVec2 = IVec2::new(7, 1);
    let irect =
        calculate_collider_of_size_in_cell(CURRENT_ENEMY_CELL, game.settings.enemy_size, TILE_SIZE);

    const CURRENT_PATH_STEP: usize = 0;
    const CURRENT_STATE_TICK: i32 = 0;
    let enemy = Enemy::new(
        EnemyKind::Slime,
        irect,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Moving,
        CURRENT_STATE_TICK,
        CURRENT_PATH_STEP,
        CURRENT_ENEMY_CELL,
        game.settings.enemy_max_speed_meters_per_second,
        game.settings.enemy_hits_to_die,
        game.settings.necromancer_spawn_ticks,
    );
    let index_of_the_enemy = world_state_game_at_the_start.enemy_count;
    write_at(
        &mut world_state_game_at_the_start.enemies,
        index_of_the_enemy,
        enemy,
    );

    const CURRENT_PATH: [IVec2; 4] = [
        IVec2::new(CURRENT_ENEMY_CELL.x + 1, CURRENT_ENEMY_CELL.y),
        IVec2::new(CURRENT_ENEMY_CELL.x + 2, CURRENT_ENEMY_CELL.y),
        IVec2::new(CURRENT_ENEMY_CELL.x + 3, CURRENT_ENEMY_CELL.y),
        IVec2::new(CURRENT_ENEMY_CELL.x + 4, CURRENT_ENEMY_CELL.y),
    ];
    if let Some(path) = world_state_game_at_the_start
        .enemies
        .get_mut(index_of_the_enemy)
        .map(|enemy| &mut enemy.path)
    {
        for (cell_of_the_path, cell) in path.iter_mut().zip(CURRENT_PATH) {
            *cell_of_the_path = cell;
        }
    }

    if let Some(enemy) = world_state_game_at_the_start
        .enemies
        .get_mut(index_of_the_enemy)
    {
        enemy.path_length = CURRENT_PATH.len();
    }
    world_state_game_at_the_start.enemy_count += 1;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);

    const CURRENT_TICKS_WALKING_BEFORE_THE_TEST: usize =
        TICKS_PER_SECOND.unsigned_abs() as usize / 2;
    run_frames_with_commands(&mut game, &[], CURRENT_TICKS_WALKING_BEFORE_THE_TEST);

    const CURRENT_STEPS_PRESSING_P: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::RequestPauseOnOff],
        CURRENT_STEPS_PRESSING_P,
    );
    let world_state_game_at_the_pause = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_pause.is_some(),
        "the world of the test is in the game scene at the pause"
    );
    let Some(world_state_game_at_the_pause) = world_state_game_at_the_pause else {
        return;
    };

    let collider_at_the_pause = world_state_game_at_the_pause
        .enemies
        .first()
        .map_or_default(|enemy| enemy.collider);

    const CURRENT_STEPS_WHILE_PAUSED: usize = TICKS_PER_SECOND.unsigned_abs() as usize;
    run_frames_with_commands(&mut game, &[], CURRENT_STEPS_WHILE_PAUSED);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene while paused"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let collider_at_the_end = world_state_game_at_the_end
        .enemies
        .first()
        .map_or_default(|enemy| enemy.collider);
    assert!(
        collider_at_the_end == collider_at_the_pause,
        "the collider of the enemy that walks its path should stay {collider_at_the_pause:?} during {CURRENT_STEPS_WHILE_PAUSED} paused ticks, it is {collider_at_the_end:?}"
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn scene_assert_that_enemy_walks_at_same_velocity_after_a_pause() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);

    const CURRENT_ENEMY_CELL: IVec2 = IVec2::new(7, 1);
    let irect =
        calculate_collider_of_size_in_cell(CURRENT_ENEMY_CELL, game.settings.enemy_size, TILE_SIZE);

    const CURRENT_PATH_STEP: usize = 0;
    const CURRENT_STATE_TICK: i32 = 0;
    let enemy = Enemy::new(
        EnemyKind::Slime,
        irect,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Moving,
        CURRENT_STATE_TICK,
        CURRENT_PATH_STEP,
        CURRENT_ENEMY_CELL,
        game.settings.enemy_max_speed_meters_per_second,
        game.settings.enemy_hits_to_die,
        game.settings.necromancer_spawn_ticks,
    );
    let index_of_the_enemy = world_state_game_at_the_start.enemy_count;
    write_at(
        &mut world_state_game_at_the_start.enemies,
        index_of_the_enemy,
        enemy,
    );

    const CURRENT_PATH: [IVec2; 4] = [
        IVec2::new(CURRENT_ENEMY_CELL.x + 1, CURRENT_ENEMY_CELL.y),
        IVec2::new(CURRENT_ENEMY_CELL.x + 2, CURRENT_ENEMY_CELL.y),
        IVec2::new(CURRENT_ENEMY_CELL.x + 3, CURRENT_ENEMY_CELL.y),
        IVec2::new(CURRENT_ENEMY_CELL.x + 4, CURRENT_ENEMY_CELL.y),
    ];
    if let Some(path) = world_state_game_at_the_start
        .enemies
        .get_mut(index_of_the_enemy)
        .map(|enemy| &mut enemy.path)
    {
        for (cell_of_the_path, cell) in path.iter_mut().zip(CURRENT_PATH) {
            *cell_of_the_path = cell;
        }
    }

    if let Some(enemy) = world_state_game_at_the_start
        .enemies
        .get_mut(index_of_the_enemy)
    {
        enemy.path_length = CURRENT_PATH.len();
    }
    world_state_game_at_the_start.enemy_count += 1;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);

    const CURRENT_TICKS_WALKING_BEFORE_THE_TEST: usize =
        TICKS_PER_SECOND.unsigned_abs() as usize / 2;
    run_frames_with_commands(&mut game, &[], CURRENT_TICKS_WALKING_BEFORE_THE_TEST);

    const CURRENT_STEPS_PRESSING_P: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::RequestPauseOnOff],
        CURRENT_STEPS_PRESSING_P,
    );

    const CURRENT_STEPS_WHILE_PAUSED: usize = TICKS_PER_SECOND.unsigned_abs() as usize;
    run_frames_with_commands(&mut game, &[], CURRENT_STEPS_WHILE_PAUSED);
    run_frames_with_commands(
        &mut game,
        &[InputCommand::RequestPauseOnOff],
        CURRENT_STEPS_PRESSING_P,
    );

    const CURRENT_TICKS_AFTER_THE_PAUSE: usize = TICKS_PER_SECOND.unsigned_abs() as usize / 4;
    run_frames_with_commands(&mut game, &[], CURRENT_TICKS_AFTER_THE_PAUSE);

    let ticks_walking = CURRENT_TICKS_WALKING_BEFORE_THE_TEST
        + CURRENT_STEPS_PRESSING_P
        + CURRENT_TICKS_AFTER_THE_PAUSE;

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let velocity_of_the_enemy = world_state_game
        .enemies
        .first()
        .map_or_default(|enemy| enemy.velocity);

    const EXPECTED_VELOCITY: IVec2 = IVec2::new(METER / 3, 0);
    assert!(
        velocity_of_the_enemy == EXPECTED_VELOCITY,
        "the velocity of the enemy that walks right on its path should be {EXPECTED_VELOCITY} after the pause as after {ticks_walking} ticks without a pause, it is {velocity_of_the_enemy}"
    );
}

#[test]
fn scene_assert_that_explosion_is_gone_when_its_time_runs_out() {
    let game_settings = SETTINGS_AT_START;
    let ticks_from_the_drop =
        usize::try_from(game_settings.bomb_fuse_ticks + game_settings.explosion_ticks).unwrap_or(0);
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);
    let (_cell_of_the_dropped_bomb, ticks_since_the_drop) =
        drop_a_bomb_and_walk_down_out_of_its_blast(&mut game);
    run_frames_with_commands(&mut game, &[], ticks_from_the_drop - ticks_since_the_drop);

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const EXPECTED_EXPLOSION_COUNT: usize = 0;
    assert!(
        world_state_game.explosion_count == EXPECTED_EXPLOSION_COUNT,
        "the explosions of the world after the time of the explosion ran out should be {EXPECTED_EXPLOSION_COUNT}, they are {}",
        world_state_game.explosion_count
    );
}

#[test]
fn scene_assert_that_explosion_sets_shake_of_game_info() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_PLAYER_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_world_state.player = create_player_in_cell(
        IVec2::new(CURRENT_PLAYER_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;

    let ticks_of_the_test = game_settings.bomb_fuse_ticks;
    game.settings.enemy_idle_ticks = ticks_of_the_test + 1;

    let cell_of_the_bomb =
        calculate_cell_under_collider(world_state_game_world_state.player.collider, TILE_SIZE);
    let cell_of_the_enemy = IVec2::new(cell_of_the_bomb.x + game_settings.blast_tiles, CURRENT_ROW);
    let enemy_collider =
        calculate_collider_of_size_in_cell(cell_of_the_enemy, game_settings.enemy_size, TILE_SIZE);
    let enemy = Enemy::new(
        EnemyKind::Slime,
        enemy_collider,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Idle,
        0,
        0,
        cell_of_the_enemy,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_hits_to_die,
        game_settings.necromancer_spawn_ticks,
    );
    write_at(
        &mut world_state_game_world_state.enemies,
        world_state_game_world_state.enemy_count,
        enemy,
    );
    world_state_game_world_state.enemy_count += 1;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or(0);

    let (_cell_of_the_dropped_bomb, ticks_since_the_drop) =
        drop_a_bomb_and_walk_down_out_of_its_blast(&mut game);
    let ticks_of_the_rest_of_the_fuse =
        usize::try_from(game_settings.bomb_fuse_ticks).unwrap_or(0) - ticks_since_the_drop;
    run_frames_with_commands(&mut game, &[], ticks_of_the_rest_of_the_fuse);

    assert!(
        read_world_state_of_game(game.current_scene.as_ref()).is_some(),
        "the world of the test is in the game scene after the last step"
    );

    const EXPECTED_SHAKE: i32 = 2868;
    assert!(
        game.shake == EXPECTED_SHAKE,
        "the shake of the game state should be {EXPECTED_SHAKE}, it is {}",
        game.shake
    );
}

#[test]
fn scene_assert_that_explosion_shows_until_its_time_runs_out() {
    let game_settings = SETTINGS_AT_START;
    let ticks_from_the_drop =
        usize::try_from(game_settings.bomb_fuse_ticks + game_settings.explosion_ticks).unwrap_or(0)
            - 1;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);
    let (_cell_of_the_dropped_bomb, ticks_since_the_drop) =
        drop_a_bomb_and_walk_down_out_of_its_blast(&mut game);
    run_frames_with_commands(&mut game, &[], ticks_from_the_drop - ticks_since_the_drop);

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const EXPECTED_EXPLOSION_COUNT: usize = 1;
    assert!(
        world_state_game.explosion_count == EXPECTED_EXPLOSION_COUNT,
        "the explosions of the world one step before the time of the explosion runs out should be {EXPECTED_EXPLOSION_COUNT}, they are {}",
        world_state_game.explosion_count
    );
}

#[test]
fn scene_assert_that_explosion_stands_on_cell_of_bomb() {
    let game_settings = SETTINGS_AT_START;
    let ticks_from_the_drop =
        usize::try_from(game_settings.bomb_fuse_ticks + game_settings.explosion_ticks).unwrap_or(0)
            - 1;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);
    let (_cell_of_the_dropped_bomb, ticks_since_the_drop) =
        drop_a_bomb_and_walk_down_out_of_its_blast(&mut game);
    run_frames_with_commands(&mut game, &[], ticks_from_the_drop - ticks_since_the_drop);

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    assert!(
        world_state_game.explosion_count >= 1,
        "the world of the test holds the explosion of the bomb"
    );

    let cell_of_the_explosion = world_state_game
        .explosions
        .first()
        .map_or_default(|explosion| explosion.cell);

    const EXPECTED_CELL_OF_THE_EXPLOSION: IVec2 = IVec2::new(1, 1);
    assert!(
        cell_of_the_explosion == EXPECTED_CELL_OF_THE_EXPLOSION,
        "the cell of the explosion should be the cell {EXPECTED_CELL_OF_THE_EXPLOSION} of the bomb, it is {cell_of_the_explosion}"
    );
}

#[test]
fn scene_assert_that_f12_hides_debug_interface_in_scene_game() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );

    if !press_f12_twice_in_scene(&mut game, "GAME") {
        return;
    }

    const EXPECTED_THE_INTERFACE_IS_SHOWN: bool = false;
    assert!(
        game.debug_enabled == EXPECTED_THE_INTERFACE_IS_SHOWN,
        "that the debug interface of the GAME scene shows after a second F12 should be {EXPECTED_THE_INTERFACE_IS_SHOWN}, it is {}",
        game.debug_enabled
    );
}

#[test]
fn scene_assert_that_footstep_sound_plays_when_player_takes_a_step() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_CELL: IVec2 = IVec2::new(1, 1);
    world_state_game_at_the_start.player = create_player_in_cell(
        CURRENT_CELL,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);

    const CURRENT_TICKS_OF_THE_START_OF_A_STEP: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyMoveRight],
        CURRENT_TICKS_OF_THE_START_OF_A_STEP,
    );

    assert!(
        read_world_state_of_game(game.current_scene.as_ref()).is_some(),
        "the world of the test is in the game scene after the last step"
    );

    const EXPECTED_SOUNDS_TO_PLAY: [SoundKind; 1] = [SoundKind::Footstep];
    assert!(
        SOUND_KINDS.iter().all(|sound_kind| {
            is_sound_to_play(&game.sounds, *sound_kind)
                == EXPECTED_SOUNDS_TO_PLAY.contains(sound_kind)
        }),
        "the sounds to play after the player starts a step to the right should be {EXPECTED_SOUNDS_TO_PLAY:?}, they are {:?}",
        game.sounds
            .iter()
            .map(|sound| sound.to_play)
            .collect::<Vec<bool>>()
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn scene_assert_that_game_is_not_lost_when_an_enemy_takes_one_of_several_lives() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_START_CELL_OF_THE_PLAYER: IVec2 = START_CELL_OF_THE_PLAYER;
    const CURRENT_CELL_OF_THE_PLAYER: IVec2 = IVec2::new(
        CURRENT_START_CELL_OF_THE_PLAYER.x + 1,
        CURRENT_START_CELL_OF_THE_PLAYER.y,
    );
    world_state_game_at_the_start.player = create_player_in_cell(
        CURRENT_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.player.lives = game_settings.lives_at_the_start;

    let collider = calculate_collider_of_size_in_cell(
        IVec2::new(
            CURRENT_CELL_OF_THE_PLAYER.x + 1,
            CURRENT_CELL_OF_THE_PLAYER.y,
        ),
        game.settings.enemy_size,
        TILE_SIZE,
    );

    const CURRENT_PATH_STEP: usize = 0;
    const CURRENT_STATE_TICK: i32 = 0;
    let enemy = Enemy::new(
        EnemyKind::Slime,
        collider,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Moving,
        CURRENT_STATE_TICK,
        CURRENT_PATH_STEP,
        IVec2::new(
            CURRENT_CELL_OF_THE_PLAYER.x + 1,
            CURRENT_CELL_OF_THE_PLAYER.y,
        ),
        game.settings.enemy_max_speed_meters_per_second,
        game.settings.enemy_hits_to_die,
        game.settings.necromancer_spawn_ticks,
    );
    write_at(&mut world_state_game_at_the_start.enemies, 0, enemy);
    if let Some(cell_of_the_path) = world_state_game_at_the_start
        .enemies
        .first_mut()
        .map(|enemy| &mut enemy.path)
        .and_then(|path| path.get_mut(CURRENT_PATH_STEP))
    {
        *cell_of_the_path = IVec2::new(CURRENT_CELL_OF_THE_PLAYER.x, CURRENT_CELL_OF_THE_PLAYER.y);
    }
    if let Some(enemy) = world_state_game_at_the_start.enemies.first_mut() {
        enemy.path_length = 1;
    }
    world_state_game_at_the_start.enemy_count = 1;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);

    for _ in 0..game.settings.enemy_state_ticks {
        let Some(world_state_game) = read_world_state_of_game(game.current_scene.as_ref()) else {
            break;
        };
        if world_state_game.player.lives < game_settings.lives_at_the_start {
            break;
        }

        run_frames_with_commands(&mut game, &[], 1);
    }

    assert!(
        read_world_state_of_game(game.current_scene.as_ref()).is_some(),
        "the world of the test is in the game scene after the last step"
    );

    const EXPECTED_LEVEL_OUTCOME: LevelOutcomeKind = LevelOutcomeKind::None;
    assert!(
        game.level_outcome == EXPECTED_LEVEL_OUTCOME,
        "the level outcome after an enemy took one of 3 lives should be {EXPECTED_LEVEL_OUTCOME:?}, it is {:?}",
        game.level_outcome
    );
}

#[test]
fn scene_assert_that_game_is_not_lost_when_blast_takes_one_of_several_lives() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);

    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyMoveRight],
        calculate_ticks_of_one_cell_of_player(),
    );

    const CURRENT_TICKS_DROPPING_THE_BOMB: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyDropBomb],
        CURRENT_TICKS_DROPPING_THE_BOMB,
    );
    let ticks_standing_on_the_bomb = usize::try_from(game_settings.bomb_fuse_ticks).unwrap_or(0)
        - CURRENT_TICKS_DROPPING_THE_BOMB;
    run_frames_with_commands(&mut game, &[], ticks_standing_on_the_bomb);

    assert!(
        read_world_state_of_game(game.current_scene.as_ref()).is_some(),
        "the world of the test is in the game scene after the last step"
    );

    const EXPECTED_LEVEL_OUTCOME: LevelOutcomeKind = LevelOutcomeKind::None;
    assert!(
        game.level_outcome == EXPECTED_LEVEL_OUTCOME,
        "the level outcome after the blast took one life should be {EXPECTED_LEVEL_OUTCOME:?}, it is {:?}",
        game.level_outcome
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn scene_assert_that_game_stays_lost_while_lose_screen_shows() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    world_state_game_world_state.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or(0);

    const CURRENT_ENEMY_CELL: IVec2 = IVec2::new(9, 1);
    let collider_of_the_enemy =
        calculate_collider_of_size_in_cell(CURRENT_ENEMY_CELL, game_settings.enemy_size, TILE_SIZE);

    const CURRENT_PATH_STEP: usize = 0;
    const CURRENT_STATE_TICK: i32 = 0;
    let enemy = Enemy::new(
        EnemyKind::Slime,
        collider_of_the_enemy,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Moving,
        CURRENT_STATE_TICK,
        CURRENT_PATH_STEP,
        CURRENT_ENEMY_CELL,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_hits_to_die,
        game_settings.necromancer_spawn_ticks,
    );
    write_at(&mut world_state_game_world_state.enemies, 0, enemy);

    const CURRENT_PATH: [IVec2; 2] = [
        IVec2::new(CURRENT_ENEMY_CELL.x + 1, CURRENT_ENEMY_CELL.y),
        IVec2::new(CURRENT_ENEMY_CELL.x + 2, CURRENT_ENEMY_CELL.y),
    ];
    if let Some(path) = world_state_game_world_state
        .enemies
        .first_mut()
        .map(|enemy| &mut enemy.path)
    {
        for (cell_of_the_path, cell) in path.iter_mut().zip(CURRENT_PATH) {
            *cell_of_the_path = cell;
        }
    }

    if let Some(enemy) = world_state_game_world_state.enemies.first_mut() {
        enemy.path_length = CURRENT_PATH.len();
    }
    world_state_game_world_state.enemy_count = 1;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or(0);

    const CURRENT_LIVES_OF_THE_PLAYER: i32 = 0;
    world_state_game_world_state.player.lives = CURRENT_LIVES_OF_THE_PLAYER;

    const CURRENT_TICKS_OF_THE_LEVEL: i32 = 100;
    world_state_game_world_state.ticks_of_the_level = CURRENT_TICKS_OF_THE_LEVEL;

    const CURRENT_LEVEL_OUTCOME: LevelOutcomeKind = LevelOutcomeKind::Lost;
    game.level_outcome = CURRENT_LEVEL_OUTCOME;

    const CURRENT_STEPS_WHILE_THE_LOSE_SCREEN_SHOWS: usize =
        TICKS_PER_SECOND.unsigned_abs() as usize;
    run_frames_with_commands(&mut game, &[], CURRENT_STEPS_WHILE_THE_LOSE_SCREEN_SHOWS);

    assert!(
        read_world_state_of_game(game.current_scene.as_ref()).is_some(),
        "the world of the test is in the game scene while the lose screen shows"
    );

    const EXPECTED_LEVEL_OUTCOME: LevelOutcomeKind = LevelOutcomeKind::Lost;
    assert!(
        game.level_outcome == EXPECTED_LEVEL_OUTCOME,
        "the level outcome after a second of steps on the lose screen should be {EXPECTED_LEVEL_OUTCOME:?}, it is {:?}",
        game.level_outcome
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn scene_assert_that_level_time_stands_still_while_lose_screen_shows() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    world_state_game_world_state.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or(0);

    const CURRENT_ENEMY_CELL: IVec2 = IVec2::new(9, 1);
    let collider_of_the_enemy =
        calculate_collider_of_size_in_cell(CURRENT_ENEMY_CELL, game_settings.enemy_size, TILE_SIZE);

    const CURRENT_PATH_STEP: usize = 0;
    const CURRENT_STATE_TICK: i32 = 0;
    let enemy = Enemy::new(
        EnemyKind::Slime,
        collider_of_the_enemy,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Moving,
        CURRENT_STATE_TICK,
        CURRENT_PATH_STEP,
        CURRENT_ENEMY_CELL,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_hits_to_die,
        game_settings.necromancer_spawn_ticks,
    );
    write_at(&mut world_state_game_world_state.enemies, 0, enemy);

    const CURRENT_PATH: [IVec2; 2] = [
        IVec2::new(CURRENT_ENEMY_CELL.x + 1, CURRENT_ENEMY_CELL.y),
        IVec2::new(CURRENT_ENEMY_CELL.x + 2, CURRENT_ENEMY_CELL.y),
    ];
    if let Some(path) = world_state_game_world_state
        .enemies
        .first_mut()
        .map(|enemy| &mut enemy.path)
    {
        for (cell_of_the_path, cell) in path.iter_mut().zip(CURRENT_PATH) {
            *cell_of_the_path = cell;
        }
    }

    if let Some(enemy) = world_state_game_world_state.enemies.first_mut() {
        enemy.path_length = CURRENT_PATH.len();
    }
    world_state_game_world_state.enemy_count = 1;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or(0);

    const CURRENT_LIVES_OF_THE_PLAYER: i32 = 0;
    world_state_game_world_state.player.lives = CURRENT_LIVES_OF_THE_PLAYER;

    const CURRENT_TICKS_OF_THE_LEVEL: i32 = 100;
    world_state_game_world_state.ticks_of_the_level = CURRENT_TICKS_OF_THE_LEVEL;

    const CURRENT_LEVEL_OUTCOME: LevelOutcomeKind = LevelOutcomeKind::Lost;
    game.level_outcome = CURRENT_LEVEL_OUTCOME;

    const CURRENT_STEPS_WHILE_THE_LOSE_SCREEN_SHOWS: usize =
        TICKS_PER_SECOND.unsigned_abs() as usize;
    run_frames_with_commands(&mut game, &[], CURRENT_STEPS_WHILE_THE_LOSE_SCREEN_SHOWS);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene while the lose screen shows"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    const EXPECTED_TICKS_OF_THE_LEVEL: i32 = 100;
    assert!(
        world_state_game_at_the_end.ticks_of_the_level == EXPECTED_TICKS_OF_THE_LEVEL,
        "the ticks of the level after a second of steps on the lose screen should still be {EXPECTED_TICKS_OF_THE_LEVEL}, they are {}",
        world_state_game_at_the_end.ticks_of_the_level
    );
}

#[test]
fn scene_assert_that_levels_1_and_2_of_one_game_seed_have_different_destructible_walls() {
    let mut game_settings_of_level_1 = SETTINGS_AT_START;
    game_settings_of_level_1.level_at_the_start = 1;
    let mut game_of_level_1 = GameInfo::default();
    setup_game(
        &mut game_of_level_1,
        game_settings_of_level_1,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_1_set_up = try_set_up_a_new_game(
        &mut game_of_level_1.current_scene,
        game_settings_of_level_1.bombs_lit_at_a_time,
        game_settings_of_level_1.enemies_per_level,
        game_settings_of_level_1.enemy_hits_to_die,
        game_settings_of_level_1.enemy_max_speed_meters_per_second,
        game_settings_of_level_1.enemy_size,
        game_settings_of_level_1.level_at_the_start,
        game_settings_of_level_1.lives_at_the_start,
        game_settings_of_level_1.necromancer_spawn_ticks,
        game_settings_of_level_1.player_max_speed_meters_per_second,
        game_settings_of_level_1.player_size,
        game_settings_of_level_1.seed,
        1,
        false,
    );
    assert!(
        level_1_set_up,
        "level {} of the test is set up: {level_1_set_up}",
        1
    );

    let mut game_settings_of_level_2 = SETTINGS_AT_START;
    game_settings_of_level_2.level_at_the_start = 2;
    let mut game_of_level_2 = GameInfo::default();
    setup_game(
        &mut game_of_level_2,
        game_settings_of_level_2,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_2_set_up = try_set_up_a_new_game(
        &mut game_of_level_2.current_scene,
        game_settings_of_level_2.bombs_lit_at_a_time,
        game_settings_of_level_2.enemies_per_level,
        game_settings_of_level_2.enemy_hits_to_die,
        game_settings_of_level_2.enemy_max_speed_meters_per_second,
        game_settings_of_level_2.enemy_size,
        game_settings_of_level_2.level_at_the_start,
        game_settings_of_level_2.lives_at_the_start,
        game_settings_of_level_2.necromancer_spawn_ticks,
        game_settings_of_level_2.player_max_speed_meters_per_second,
        game_settings_of_level_2.player_size,
        game_settings_of_level_2.seed,
        2,
        false,
    );
    assert!(
        level_2_set_up,
        "level {} of the test is set up: {level_2_set_up}",
        2
    );

    let world_state_of_level_1 = read_world_state_of_game(game_of_level_1.current_scene.as_ref());
    let world_state_of_level_2 = read_world_state_of_game(game_of_level_2.current_scene.as_ref());
    assert!(
        world_state_of_level_1.is_some() && world_state_of_level_2.is_some(),
        "the worlds of both levels are in the game scene"
    );
    let (Some(world_state_of_level_1), Some(world_state_of_level_2)) =
        (world_state_of_level_1, world_state_of_level_2)
    else {
        return;
    };

    let grid_of_level_1 = &world_state_of_level_1.level_grid;
    let grid_of_level_2 = &world_state_of_level_2.level_grid;
    let walls_of_level_1 = grid_of_level_1
        .walls_destructible
        .get(..grid_of_level_1.wall_destructible_count)
        .unwrap_or(&[]);
    let walls_of_level_2 = grid_of_level_2
        .walls_destructible
        .get(..grid_of_level_2.wall_destructible_count)
        .unwrap_or(&[]);
    let mut the_walls_differ = walls_of_level_1.len() != walls_of_level_2.len();
    for (wall_of_level_1, wall_of_level_2) in walls_of_level_1.iter().zip(walls_of_level_2) {
        the_walls_differ = the_walls_differ || wall_of_level_1.cell != wall_of_level_2.cell;
    }

    const EXPECTED_THE_WALLS_DIFFER: bool = true;
    assert!(
        the_walls_differ == EXPECTED_THE_WALLS_DIFFER,
        "that the destructible walls of levels 1 and 2 of one game seed differ should be {EXPECTED_THE_WALLS_DIFFER}, it is {the_walls_differ}"
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn scene_assert_that_life_pickup_is_gone_after_player_takes_it() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    world_state_game_world_state.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or(0);

    const CURRENT_START_CELL_OF_THE_PLAYER: IVec2 = START_CELL_OF_THE_PLAYER;
    const CURRENT_PICKUP_CELL: IVec2 = IVec2::new(
        CURRENT_START_CELL_OF_THE_PLAYER.x + 1,
        CURRENT_START_CELL_OF_THE_PLAYER.y,
    );
    let wall = Wall::new(CURRENT_PICKUP_CELL, true);
    write_at(
        &mut world_state_game_world_state.level_grid.walls_destructible,
        world_state_game_world_state
            .level_grid
            .wall_destructible_count,
        wall,
    );
    world_state_game_world_state
        .level_grid
        .wall_destructible_count += 1;

    const CURRENT_PICKUP_VISIBLE: bool = false;
    let pickup = Pickup::new(
        PickupKind::Life,
        CURRENT_PICKUP_CELL,
        CURRENT_PICKUP_VISIBLE,
    );
    write_at(
        &mut world_state_game_world_state.level_grid.pickups,
        world_state_game_world_state.level_grid.pickup_count,
        pickup,
    );
    world_state_game_world_state.level_grid.pickup_count += 1;
    let cell_of_the_bomb = IVec2::new(
        CURRENT_PICKUP_CELL.x + game_settings.blast_tiles,
        CURRENT_PICKUP_CELL.y,
    );

    const CURRENT_FUSE_TICK: i32 = 1;
    let bomb = Bomb::new(cell_of_the_bomb, CURRENT_FUSE_TICK, true);
    write_at(
        &mut world_state_game_world_state.bombs,
        world_state_game_world_state.bomb_count,
        bomb,
    );
    world_state_game_world_state.bomb_count += 1;

    const CURRENT_STEPS_UNTIL_THE_BLAST: usize = CURRENT_FUSE_TICK.unsigned_abs() as usize;
    run_frames_with_commands(&mut game, &[], CURRENT_STEPS_UNTIL_THE_BLAST);
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyMoveRight],
        calculate_ticks_of_one_cell_of_player(),
    );

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    const EXPECTED_PICKUP_COUNT: usize = 0;
    assert!(
        world_state_game_at_the_end.level_grid.pickup_count == EXPECTED_PICKUP_COUNT,
        "the pickups of the world after the player took the life pickup should be {EXPECTED_PICKUP_COUNT}, they are {}",
        world_state_game_at_the_end.level_grid.pickup_count
    );
}

#[test]
fn scene_assert_that_lives_left_stay_on_next_level() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);
    game.level = game_settings.level_at_the_start;
    world_state_game_at_the_start.player.lives = LIVES_OF_THE_PLAYER_WHO_CHOOSES_NEXT_LEVEL;
    world_state_game_at_the_start.player.bomb_limit =
        BOMB_LIMIT_OF_THE_PLAYER_WHO_CHOOSES_NEXT_LEVEL;

    const CURRENT_DOOR_CELL: IVec2 =
        IVec2::new(START_CELL_OF_THE_PLAYER.x + 1, START_CELL_OF_THE_PLAYER.y);
    const CURRENT_DOOR_VISIBLE: bool = true;
    world_state_game_at_the_start.level_grid.door =
        Door::new(CURRENT_DOOR_CELL, CURRENT_DOOR_VISIBLE);
    if !walk_onto_door_and_choose_next_level(
        &mut game,
        game_settings.level_at_the_start,
        LIVES_OF_THE_PLAYER_WHO_CHOOSES_NEXT_LEVEL,
        BOMB_LIMIT_OF_THE_PLAYER_WHO_CHOOSES_NEXT_LEVEL,
    ) {
        return;
    }

    assert!(
        read_world_state_of_game(game.current_scene.as_ref()).is_some(),
        "the world of the test is in the game scene after the switch"
    );

    const EXPECTED_LIVES_LEFT_AFTER_THE_SWITCH: i32 = LIVES_OF_THE_PLAYER_WHO_CHOOSES_NEXT_LEVEL;
    assert!(
        game.lives_left == EXPECTED_LIVES_LEFT_AFTER_THE_SWITCH,
        "the lives left at the start of the next level should be {EXPECTED_LIVES_LEFT_AFTER_THE_SWITCH}, they are {}",
        game.lives_left
    );
}

#[test]
fn scene_assert_that_lives_of_a_player_stay_on_next_level() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);
    game.level = game_settings.level_at_the_start;
    world_state_game_at_the_start.player.lives = LIVES_OF_THE_PLAYER_WHO_CHOOSES_NEXT_LEVEL;
    world_state_game_at_the_start.player.bomb_limit =
        BOMB_LIMIT_OF_THE_PLAYER_WHO_CHOOSES_NEXT_LEVEL;

    const CURRENT_DOOR_CELL: IVec2 =
        IVec2::new(START_CELL_OF_THE_PLAYER.x + 1, START_CELL_OF_THE_PLAYER.y);
    const CURRENT_DOOR_VISIBLE: bool = true;
    world_state_game_at_the_start.level_grid.door =
        Door::new(CURRENT_DOOR_CELL, CURRENT_DOOR_VISIBLE);
    if !walk_onto_door_and_choose_next_level(
        &mut game,
        game_settings.level_at_the_start,
        LIVES_OF_THE_PLAYER_WHO_CHOOSES_NEXT_LEVEL,
        BOMB_LIMIT_OF_THE_PLAYER_WHO_CHOOSES_NEXT_LEVEL,
    ) {
        return;
    }

    let world_state_game_after_the_switch = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_after_the_switch.is_some(),
        "the world of the test is in the game scene after the switch"
    );
    let Some(world_state_game_after_the_switch) = world_state_game_after_the_switch else {
        return;
    };

    const EXPECTED_LIVES_AFTER_THE_SWITCH: i32 = LIVES_OF_THE_PLAYER_WHO_CHOOSES_NEXT_LEVEL;
    assert!(
        world_state_game_after_the_switch.player.lives == EXPECTED_LIVES_AFTER_THE_SWITCH,
        "the lives of the player at the start of the next level should be {EXPECTED_LIVES_AFTER_THE_SWITCH}, they are {}",
        world_state_game_after_the_switch.player.lives
    );
}

#[test]
fn scene_assert_that_lives_of_a_player_stop_at_4() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    world_state_game_world_state.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or(0);

    const CURRENT_LIVES: i32 = LIVES_MAX;
    world_state_game_world_state.player.lives = CURRENT_LIVES;

    const CURRENT_PICKUP_VISIBLE: bool = true;
    const CURRENT_START_CELL_OF_THE_PLAYER: IVec2 = START_CELL_OF_THE_PLAYER;
    const CURRENT_PICKUP_CELL: IVec2 = IVec2::new(
        CURRENT_START_CELL_OF_THE_PLAYER.x + 1,
        CURRENT_START_CELL_OF_THE_PLAYER.y,
    );
    let pickup = Pickup::new(
        PickupKind::Life,
        CURRENT_PICKUP_CELL,
        CURRENT_PICKUP_VISIBLE,
    );
    write_at(
        &mut world_state_game_world_state.level_grid.pickups,
        world_state_game_world_state.level_grid.pickup_count,
        pickup,
    );
    world_state_game_world_state.level_grid.pickup_count += 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyMoveRight],
        calculate_ticks_of_one_cell_of_player(),
    );

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    const EXPECTED_LIVES: i32 = CURRENT_LIVES;
    assert!(
        world_state_game_at_the_end.player.lives == EXPECTED_LIVES,
        "the lives of a player at the most lives who walked onto a life pickup should stay {EXPECTED_LIVES}, they are {}",
        world_state_game_at_the_end.player.lives
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn scene_assert_that_necromancer_summons_bat_after_its_interval() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);

    const CURRENT_CELL_OF_THE_NECROMANCER: IVec2 = IVec2::new(7, 5);
    write_at(
        &mut world_state_game_at_the_start.enemies,
        0,
        create_enemy_in_cell(
            EnemyKind::Necromancer,
            CURRENT_CELL_OF_THE_NECROMANCER,
            game.settings.enemy_size,
            game.settings.enemy_max_speed_meters_per_second,
            game.settings.enemy_hits_to_die,
            game.settings.necromancer_spawn_ticks,
            TILE_SIZE,
        ),
    );
    world_state_game_at_the_start.enemy_count = 1;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);

    const CURRENT_CELLS_OF_THE_WALLS: [IVec2; 4] = [
        IVec2::new(6, 5),
        IVec2::new(8, 5),
        IVec2::new(7, 4),
        IVec2::new(7, 6),
    ];
    for cell in CURRENT_CELLS_OF_THE_WALLS {
        put_a_destructible_wall_in_cell(
            &mut world_state_game_at_the_start.level_grid.walls_destructible,
            &mut world_state_game_at_the_start
                .level_grid
                .wall_destructible_count,
            cell.x,
            cell.y,
        );
    }

    let ticks_of_the_interval = usize::try_from(game.settings.necromancer_spawn_ticks).unwrap_or(0);
    run_frames_with_commands(&mut game, &[], ticks_of_the_interval);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    const EXPECTED_ENEMY_COUNT: usize = 2;
    assert!(
        world_state_game_at_the_end.enemy_count == EXPECTED_ENEMY_COUNT,
        "the world holds {EXPECTED_ENEMY_COUNT} enemies after the interval of the necromancer, it holds {}",
        world_state_game_at_the_end.enemy_count
    );

    let kind_of_the_summoned_enemy = world_state_game_at_the_end
        .enemies
        .get(1)
        .map_or_default(|enemy| enemy.kind);

    const EXPECTED_KIND: EnemyKind = EnemyKind::Bat;
    assert!(
        kind_of_the_summoned_enemy == EXPECTED_KIND,
        "the enemy a necromancer summons after its interval should be a {EXPECTED_KIND:?}, it is a {kind_of_the_summoned_enemy:?}"
    );
}

#[test]
fn scene_assert_that_next_level_allows_one_bomb_at_a_time() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);
    game.level = game_settings.level_at_the_start;
    world_state_game_at_the_start.player.lives = game_settings.lives_at_the_start;
    world_state_game_at_the_start.player.bomb_limit = game_settings.bombs_lit_at_a_time;

    const CURRENT_DOOR_CELL: IVec2 =
        IVec2::new(START_CELL_OF_THE_PLAYER.x + 1, START_CELL_OF_THE_PLAYER.y);
    const CURRENT_DOOR_VISIBLE: bool = true;
    world_state_game_at_the_start.level_grid.door =
        Door::new(CURRENT_DOOR_CELL, CURRENT_DOOR_VISIBLE);
    if !walk_onto_door_and_choose_next_level(
        &mut game,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.bombs_lit_at_a_time,
    ) {
        return;
    }

    assert!(
        read_world_state_of_game(game.current_scene.as_ref()).is_some(),
        "the world of the test is in the game scene after the switch"
    );

    drop_bomb_walk_one_cell_and_drop_again(&mut game);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let (count_and_the_free_slot_of_the_lit_bombs, _free_slot_of_the_lit_bombs) =
        calculate_count_and_free_slot_of_lit_bombs(
            world_state_game_at_the_end
                .bombs
                .get(..world_state_game_at_the_end.bomb_count)
                .unwrap_or(&[]),
        );

    const EXPECTED_LIT_BOMBS: i32 = 1;
    assert!(
        count_and_the_free_slot_of_the_lit_bombs == EXPECTED_LIT_BOMBS,
        "the lit bombs of the world of the next level after a drop, a walk of one cell and a second drop should be {EXPECTED_LIT_BOMBS}, they are {count_and_the_free_slot_of_the_lit_bombs}"
    );
}

#[test]
fn scene_assert_that_next_level_has_two_enemies() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);
    game.level = game_settings.level_at_the_start;
    world_state_game_at_the_start.player.lives = game_settings.lives_at_the_start;
    world_state_game_at_the_start.player.bomb_limit = game_settings.bombs_lit_at_a_time;

    const CURRENT_DOOR_CELL: IVec2 =
        IVec2::new(START_CELL_OF_THE_PLAYER.x + 1, START_CELL_OF_THE_PLAYER.y);
    const CURRENT_DOOR_VISIBLE: bool = true;
    world_state_game_at_the_start.level_grid.door =
        Door::new(CURRENT_DOOR_CELL, CURRENT_DOOR_VISIBLE);
    if !walk_onto_door_and_choose_next_level(
        &mut game,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.bombs_lit_at_a_time,
    ) {
        return;
    }

    let world_state_game_after_the_switch = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_after_the_switch.is_some(),
        "the world of the test is in the game scene after the switch"
    );
    let Some(world_state_game_after_the_switch) = world_state_game_after_the_switch else {
        return;
    };

    const EXPECTED_ENEMY_COUNT_AFTER_THE_SWITCH: usize = 2;
    assert!(
        world_state_game_after_the_switch.enemy_count == EXPECTED_ENEMY_COUNT_AFTER_THE_SWITCH,
        "the enemies of the world of the next level at its start should be {EXPECTED_ENEMY_COUNT_AFTER_THE_SWITCH}, they are {}",
        world_state_game_after_the_switch.enemy_count
    );
}

#[test]
fn scene_assert_that_next_level_starts_not_won() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);
    game.level = game_settings.level_at_the_start;
    world_state_game_at_the_start.player.lives = game_settings.lives_at_the_start;
    world_state_game_at_the_start.player.bomb_limit = game_settings.bombs_lit_at_a_time;

    const CURRENT_DOOR_CELL: IVec2 =
        IVec2::new(START_CELL_OF_THE_PLAYER.x + 1, START_CELL_OF_THE_PLAYER.y);
    const CURRENT_DOOR_VISIBLE: bool = true;
    world_state_game_at_the_start.level_grid.door =
        Door::new(CURRENT_DOOR_CELL, CURRENT_DOOR_VISIBLE);
    if !walk_onto_door_and_choose_next_level(
        &mut game,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.bombs_lit_at_a_time,
    ) {
        return;
    }

    assert!(
        read_world_state_of_game(game.current_scene.as_ref()).is_some(),
        "the world of the test is in the game scene after the switch"
    );

    const EXPECTED_LEVEL_OUTCOME_AFTER_THE_SWITCH: LevelOutcomeKind = LevelOutcomeKind::None;
    assert!(
        game.level_outcome == EXPECTED_LEVEL_OUTCOME_AFTER_THE_SWITCH,
        "the level outcome at the start of the next level should be {EXPECTED_LEVEL_OUTCOME_AFTER_THE_SWITCH:?}, it is {:?}",
        game.level_outcome
    );
}

#[test]
fn scene_assert_that_next_level_starts_without_bombs() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);
    game.level = game_settings.level_at_the_start;
    world_state_game_at_the_start.player.lives = game_settings.lives_at_the_start;
    world_state_game_at_the_start.player.bomb_limit = game_settings.bombs_lit_at_a_time;

    const CURRENT_DOOR_CELL: IVec2 =
        IVec2::new(START_CELL_OF_THE_PLAYER.x + 1, START_CELL_OF_THE_PLAYER.y);
    const CURRENT_DOOR_VISIBLE: bool = true;
    world_state_game_at_the_start.level_grid.door =
        Door::new(CURRENT_DOOR_CELL, CURRENT_DOOR_VISIBLE);
    if !walk_onto_door_and_choose_next_level(
        &mut game,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.bombs_lit_at_a_time,
    ) {
        return;
    }

    let world_state_game_after_the_switch = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_after_the_switch.is_some(),
        "the world of the test is in the game scene after the switch"
    );
    let Some(world_state_game_after_the_switch) = world_state_game_after_the_switch else {
        return;
    };

    const EXPECTED_BOMB_COUNT_AFTER_THE_SWITCH: usize = 0;
    assert!(
        world_state_game_after_the_switch.bomb_count == EXPECTED_BOMB_COUNT_AFTER_THE_SWITCH,
        "the bombs of the world of the next level at its start should be {EXPECTED_BOMB_COUNT_AFTER_THE_SWITCH}, they are {}",
        world_state_game_after_the_switch.bomb_count
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn scene_assert_that_no_corner_enemy_spawns_within_19_tiles_of_player() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);

    const CURRENT_LEVEL_BEFORE_THE_LEVEL_WITH_THE_LARGEST_MAP: i32 = 39;
    game.level = CURRENT_LEVEL_BEFORE_THE_LEVEL_WITH_THE_LARGEST_MAP;
    world_state_game_at_the_start.player.lives = game_settings.lives_at_the_start;
    world_state_game_at_the_start.player.bomb_limit = game_settings.bombs_lit_at_a_time;

    const CURRENT_DOOR_CELL: IVec2 =
        IVec2::new(START_CELL_OF_THE_PLAYER.x + 1, START_CELL_OF_THE_PLAYER.y);
    const CURRENT_DOOR_VISIBLE: bool = true;
    world_state_game_at_the_start.level_grid.door =
        Door::new(CURRENT_DOOR_CELL, CURRENT_DOOR_VISIBLE);
    if !walk_onto_door_and_choose_next_level(
        &mut game,
        CURRENT_LEVEL_BEFORE_THE_LEVEL_WITH_THE_LARGEST_MAP,
        game_settings.lives_at_the_start,
        game_settings.bombs_lit_at_a_time,
    ) {
        return;
    }

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the switch"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    const CURRENT_LEVEL_WITH_THE_LARGEST_MAP: i32 = 40;
    assert!(
        game.level == CURRENT_LEVEL_WITH_THE_LARGEST_MAP,
        "the level after the player chose the next level is the level 40 of the largest map"
    );

    let size_of_the_largest_level = calculate_size_of_level(
        CURRENT_LEVEL_WITH_THE_LARGEST_MAP,
        game.settings.level_at_the_start,
        game.settings.seed,
    );
    assert!(
        world_state_game_at_the_end.level_grid.level_size == size_of_the_largest_level,
        "the size of the level after the player chose the next level is the largest map"
    );

    let cell_of_the_player =
        calculate_cell_under_collider(world_state_game_at_the_end.player.collider, TILE_SIZE);
    let mut corner_enemies_within_the_tiles = 0;
    let colliders_of_the_corner_enemies = world_state_game_at_the_end
        .enemies
        .get(..usize::try_from(game.settings.enemies_per_level).unwrap_or(0))
        .unwrap_or(&[])
        .iter()
        .map(|enemy| &enemy.collider);

    const CURRENT_TILES_AT_LEAST: i32 = 19;
    for collider_of_the_enemy in colliders_of_the_corner_enemies {
        let cell_of_the_enemy = calculate_cell_under_collider(*collider_of_the_enemy, TILE_SIZE);
        let tiles_between = (cell_of_the_enemy.x - cell_of_the_player.x).abs()
            + (cell_of_the_enemy.y - cell_of_the_player.y).abs();
        if tiles_between < CURRENT_TILES_AT_LEAST {
            corner_enemies_within_the_tiles += 1;
        }
    }

    const EXPECTED_CORNER_ENEMIES_WITHIN_THE_TILES: i32 = 0;
    assert!(
        corner_enemies_within_the_tiles == EXPECTED_CORNER_ENEMIES_WITHIN_THE_TILES,
        "the corner enemies that stand within {CURRENT_TILES_AT_LEAST} tiles of the player should be {EXPECTED_CORNER_ENEMIES_WITHIN_THE_TILES}, they are {corner_enemies_within_the_tiles}"
    );
}

#[test]
fn scene_assert_that_p_key_pauses_world_of_game_screen() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_at_the_start.player = create_player_in_cell(
        IVec2::new(CURRENT_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );

    const CURRENT_TICKS_PAUSING: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::RequestPauseOnOff],
        CURRENT_TICKS_PAUSING,
    );

    const CURRENT_PAUSED_TICKS: usize = 3;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyMoveDown],
        CURRENT_PAUSED_TICKS,
    );

    assert!(
        read_world_state_of_game(game.current_scene.as_ref()).is_some(),
        "the world of the test is in the game scene after the last step"
    );

    const EXPECTED_PAUSE: PauseKind = PauseKind::Paused;
    assert!(
        game.pause == EXPECTED_PAUSE,
        "the pause of the game state after the p key should be {EXPECTED_PAUSE:?}, it is {:?}",
        game.pause
    );
}

#[test]
fn scene_assert_that_particles_of_a_blast_stay_on_cells_of_cross() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_CELL_OF_THE_BOMB: IVec2 = IVec2::new(5, 5);
    world_state_game_at_the_start.player = create_player_in_cell(
        CURRENT_CELL_OF_THE_BOMB,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);
    let (cell_of_the_dropped_bomb, ticks_since_the_drop) =
        drop_a_bomb_and_walk_down_out_of_its_blast(&mut game);
    run_frames_with_commands(
        &mut game,
        &[],
        usize::try_from(game_settings.bomb_fuse_ticks).unwrap_or(0) - ticks_since_the_drop,
    );

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    assert!(
        world_state_game.particle_count > 0,
        "the blast of the test throws particles"
    );

    let mut particles_off_the_cross = 0;
    for particle in world_state_game
        .particles
        .iter()
        .take(world_state_game.particle_count)
    {
        let place = particle.place;
        let mut the_particle_stands_on_the_cross = false;
        for arm_index in 0..BLAST_ARM_COUNT {
            for length in 0..=game_settings.blast_tiles {
                let cell_of_the_arm =
                    calculate_cell_of_arm(cell_of_the_dropped_bomb, arm_index, length);
                let collider_of_the_cell =
                    calculate_collider_of_size_in_cell(cell_of_the_arm, TILE_SIZE, TILE_SIZE);
                let center_of_the_collider = calculate_center_collider(collider_of_the_cell);

                const CURRENT_DISTANCE_AT_MOST: i32 = TILE_SIZE / 2;
                let the_particle_is_near_the_cell_in_x =
                    (place.x - center_of_the_collider.x).abs() <= CURRENT_DISTANCE_AT_MOST;
                let the_particle_is_near_the_cell_in_y =
                    (place.y - center_of_the_collider.y).abs() <= CURRENT_DISTANCE_AT_MOST;
                the_particle_stands_on_the_cross = the_particle_stands_on_the_cross
                    || (the_particle_is_near_the_cell_in_x && the_particle_is_near_the_cell_in_y);
            }
        }

        if !the_particle_stands_on_the_cross {
            particles_off_the_cross += 1;
        }
    }

    const EXPECTED_PARTICLES_OFF_THE_CROSS: usize = 0;
    assert!(
        particles_off_the_cross == EXPECTED_PARTICLES_OFF_THE_CROSS,
        "the particles that stand more than half a cell from the center of every cell of the cross around the bomb at the cell {cell_of_the_dropped_bomb} should be {EXPECTED_PARTICLES_OFF_THE_CROSS}, they are {particles_off_the_cross}"
    );
}

#[test]
fn scene_assert_that_particles_of_blast_are_gone_when_their_time_runs_out() {
    let game_settings = SETTINGS_AT_START;
    let ticks_from_the_drop =
        usize::try_from(game_settings.bomb_fuse_ticks + game_settings.particle_ticks_max)
            .unwrap_or(0);
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);
    let (_cell_of_the_dropped_bomb, ticks_since_the_drop) =
        drop_a_bomb_and_walk_down_out_of_its_blast(&mut game);
    run_frames_with_commands(&mut game, &[], ticks_from_the_drop - ticks_since_the_drop);

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const EXPECTED_PARTICLE_COUNT: usize = 0;
    assert!(
        world_state_game.particle_count == EXPECTED_PARTICLE_COUNT,
        "the particles of the world after their longest time ran out should be {EXPECTED_PARTICLE_COUNT}, they are {}",
        world_state_game.particle_count
    );
}

#[test]
fn scene_assert_that_pickup_under_a_wall_shows_when_blast_breaks_the_wall() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_CELL_OF_THE_PLAYER: IVec2 = START_CELL_OF_THE_PLAYER;
    world_state_game_world_state.player = create_player_in_cell(
        CURRENT_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    const CURRENT_WALL_CELL: IVec2 = IVec2::new(3, 1);
    let wall = Wall::new(CURRENT_WALL_CELL, true);
    write_at(
        &mut world_state_game_world_state.level_grid.walls_destructible,
        world_state_game_world_state
            .level_grid
            .wall_destructible_count,
        wall,
    );
    world_state_game_world_state
        .level_grid
        .wall_destructible_count += 1;

    const CURRENT_PICKUP_VISIBLE: bool = false;
    let pickup = Pickup::new(PickupKind::Bomb, CURRENT_WALL_CELL, CURRENT_PICKUP_VISIBLE);
    let index_of_the_pickup = world_state_game_world_state.level_grid.pickup_count;
    write_at(
        &mut world_state_game_world_state.level_grid.pickups,
        index_of_the_pickup,
        pickup,
    );
    world_state_game_world_state.level_grid.pickup_count += 1;

    const CURRENT_BOMB_CELL: IVec2 = IVec2::new(CURRENT_WALL_CELL.x + 2, CURRENT_WALL_CELL.y);
    const CURRENT_FUSE_TICK: i32 = 1;
    let bomb = Bomb::new(CURRENT_BOMB_CELL, CURRENT_FUSE_TICK, true);
    write_at(
        &mut world_state_game_world_state.bombs,
        world_state_game_world_state.bomb_count,
        bomb,
    );
    world_state_game_world_state.bomb_count += 1;

    const CURRENT_TICKS: usize = 1;
    run_frames_with_commands(&mut game, &[], CURRENT_TICKS);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let the_wall_stands = world_state_game_at_the_end
        .level_grid
        .walls_destructible
        .first()
        .is_none_or(|wall| wall.standing);
    assert!(
        !the_wall_stands,
        "the blast of the bomb at the cell {CURRENT_BOMB_CELL} breaks the destructible wall at the cell {CURRENT_WALL_CELL}, the wall stands: {the_wall_stands}"
    );

    let visible_of_the_pickup = world_state_game_at_the_end
        .level_grid
        .pickups
        .get(index_of_the_pickup)
        .is_some_and(|pickup| pickup.visible);

    const EXPECTED_PICKUP_VISIBLE: bool = true;
    assert!(
        visible_of_the_pickup == EXPECTED_PICKUP_VISIBLE,
        "that the hidden pickup under the destructible wall at the cell {CURRENT_WALL_CELL} shows after the blast broke the wall should be {EXPECTED_PICKUP_VISIBLE}, it is {visible_of_the_pickup}"
    );
}

#[test]
fn scene_assert_that_player_does_not_enter_a_cell_with_a_bomb() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_CELL: IVec2 = IVec2::new(1, 1);
    world_state_game_at_the_start.player = create_player_in_cell(
        CURRENT_CELL,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );

    const CURRENT_TICKS_DROPPING_THE_BOMB: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyDropBomb],
        CURRENT_TICKS_DROPPING_THE_BOMB,
    );
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyMoveRight],
        calculate_ticks_of_one_cell_of_player(),
    );
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyMoveLeft],
        calculate_ticks_of_one_cell_of_player(),
    );

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let place_of_the_player = IVec2::new(
        world_state_game_at_the_end.player.collider.x,
        world_state_game_at_the_end.player.collider.y,
    );

    const EXPECTED_PLACE: IVec2 = IVec2::new(34 * METER / 100, 18 * METER / 100);
    assert!(
        place_of_the_player == EXPECTED_PLACE,
        "the player that held left toward the cell {CURRENT_CELL} of its bomb should stay on the center {EXPECTED_PLACE} of its own cell, it stands on {place_of_the_player}"
    );
}

#[test]
fn scene_assert_that_player_does_not_walk_into_a_breakable_wall() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_CELL: IVec2 = IVec2::new(1, 1);
    world_state_game_world_state.player = create_player_in_cell(
        CURRENT_CELL,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    const CURRENT_WALL_CELL: IVec2 = IVec2::new(CURRENT_CELL.x + 1, CURRENT_CELL.y);
    let wall = Wall::new(CURRENT_WALL_CELL, true);
    write_at(
        &mut world_state_game_world_state.level_grid.walls_destructible,
        world_state_game_world_state
            .level_grid
            .wall_destructible_count,
        wall,
    );
    world_state_game_world_state
        .level_grid
        .wall_destructible_count += 1;

    let ticks_of_one_cell = calculate_ticks_of_one_cell_of_player();
    run_frames_with_commands(&mut game, &[InputCommand::KeyMoveRight], ticks_of_one_cell);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let place_of_the_player = IVec2::new(
        world_state_game_at_the_end.player.collider.x,
        world_state_game_at_the_end.player.collider.y,
    );

    const EXPECTED_PLACE: IVec2 = IVec2::new(18 * METER / 100, 18 * METER / 100);
    assert!(
        place_of_the_player == EXPECTED_PLACE,
        "the player that held right for {ticks_of_one_cell} ticks toward the destructible wall at the cell {CURRENT_WALL_CELL} should stay on the center {EXPECTED_PLACE} of its own cell {CURRENT_CELL}, it stands on {place_of_the_player}"
    );
}

#[test]
fn scene_assert_that_player_does_not_walk_into_a_wall() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_CELL: IVec2 = IVec2::new(1, 1);
    world_state_game_world_state.player = create_player_in_cell(
        CURRENT_CELL,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    const CURRENT_WALL_CELL: IVec2 = IVec2::new(CURRENT_CELL.x + 1, CURRENT_CELL.y);
    if let Some(cell_of_the_solid_wall) = world_state_game_world_state
        .level_grid
        .walls_solid
        .get_mut(world_state_game_world_state.level_grid.wall_solid_count)
    {
        *cell_of_the_solid_wall = CURRENT_WALL_CELL;
    }
    world_state_game_world_state.level_grid.wall_solid_count += 1;

    let ticks_of_one_cell = calculate_ticks_of_one_cell_of_player();
    run_frames_with_commands(&mut game, &[InputCommand::KeyMoveRight], ticks_of_one_cell);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let place_of_the_player = IVec2::new(
        world_state_game_at_the_end.player.collider.x,
        world_state_game_at_the_end.player.collider.y,
    );

    const EXPECTED_PLACE: IVec2 = IVec2::new(18 * METER / 100, 18 * METER / 100);
    assert!(
        place_of_the_player == EXPECTED_PLACE,
        "the player that held right for {ticks_of_one_cell} ticks toward the solid wall at the cell {CURRENT_WALL_CELL} should stay on the center {EXPECTED_PLACE} of its own cell {CURRENT_CELL}, it stands on {place_of_the_player}"
    );
}

#[test]
fn scene_assert_that_player_finishes_its_move_after_key_is_released() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_CELL: IVec2 = IVec2::new(1, 1);
    world_state_game_at_the_start.player = create_player_in_cell(
        CURRENT_CELL,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );

    const CURRENT_TICKS_HOLDING_RIGHT: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyMoveRight],
        CURRENT_TICKS_HOLDING_RIGHT,
    );
    run_frames_with_commands(&mut game, &[], calculate_ticks_of_one_cell_of_player());

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let place_of_the_player = IVec2::new(
        world_state_game_at_the_end.player.collider.x,
        world_state_game_at_the_end.player.collider.y,
    );

    const EXPECTED_PLACE: IVec2 = IVec2::new(34 * METER / 100, 18 * METER / 100);
    assert!(
        place_of_the_player == EXPECTED_PLACE,
        "the player that released the key 1 tick into its move should stand on the center {EXPECTED_PLACE} of the next cell after the ticks of one cell, it stands on {place_of_the_player}"
    );
}

#[test]
fn scene_assert_that_player_goes_back_to_one_bomb_after_a_lost_life() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    world_state_game_world_state.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or(0);

    const CURRENT_BOMB_LIMIT: i32 = 3;
    world_state_game_world_state.player.bomb_limit = CURRENT_BOMB_LIMIT;

    let cell_of_the_player =
        calculate_cell_under_collider(world_state_game_world_state.player.collider, TILE_SIZE);

    const CURRENT_FUSE_TICK: i32 = 1;
    let bomb = Bomb::new(cell_of_the_player, CURRENT_FUSE_TICK, true);
    write_at(
        &mut world_state_game_world_state.bombs,
        world_state_game_world_state.bomb_count,
        bomb,
    );
    world_state_game_world_state.bomb_count += 1;

    const CURRENT_STEPS_UNTIL_THE_BLAST: i32 = CURRENT_FUSE_TICK;
    run_frames_with_commands(
        &mut game,
        &[],
        usize::try_from(CURRENT_STEPS_UNTIL_THE_BLAST).unwrap_or(0),
    );

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    const EXPECTED_BOMB_LIMIT: i32 = 1;
    assert!(
        world_state_game_at_the_end.player.bomb_limit == EXPECTED_BOMB_LIMIT,
        "the bomb limit of a player with a limit of {CURRENT_BOMB_LIMIT} after the blast took a life should be the start limit {EXPECTED_BOMB_LIMIT}, it is {}",
        world_state_game_at_the_end.player.bomb_limit
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn scene_assert_that_player_goes_back_to_start_cell_when_an_enemy_touches_player() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_START_CELL_OF_THE_PLAYER: IVec2 = START_CELL_OF_THE_PLAYER;
    const CURRENT_CELL_OF_THE_PLAYER: IVec2 = IVec2::new(
        CURRENT_START_CELL_OF_THE_PLAYER.x + 1,
        CURRENT_START_CELL_OF_THE_PLAYER.y,
    );
    world_state_game_at_the_start.player = create_player_in_cell(
        CURRENT_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.player.lives = game_settings.lives_at_the_start;

    let collider = calculate_collider_of_size_in_cell(
        IVec2::new(
            CURRENT_CELL_OF_THE_PLAYER.x + 1,
            CURRENT_CELL_OF_THE_PLAYER.y,
        ),
        game.settings.enemy_size,
        TILE_SIZE,
    );

    const CURRENT_PATH_STEP: usize = 0;
    const CURRENT_STATE_TICK: i32 = 0;
    let enemy = Enemy::new(
        EnemyKind::Slime,
        collider,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Moving,
        CURRENT_STATE_TICK,
        CURRENT_PATH_STEP,
        IVec2::new(
            CURRENT_CELL_OF_THE_PLAYER.x + 1,
            CURRENT_CELL_OF_THE_PLAYER.y,
        ),
        game.settings.enemy_max_speed_meters_per_second,
        game.settings.enemy_hits_to_die,
        game.settings.necromancer_spawn_ticks,
    );
    write_at(&mut world_state_game_at_the_start.enemies, 0, enemy);
    if let Some(cell_of_the_path) = world_state_game_at_the_start
        .enemies
        .first_mut()
        .map(|enemy| &mut enemy.path)
        .and_then(|path| path.get_mut(CURRENT_PATH_STEP))
    {
        *cell_of_the_path = IVec2::new(CURRENT_CELL_OF_THE_PLAYER.x, CURRENT_CELL_OF_THE_PLAYER.y);
    }
    if let Some(enemy) = world_state_game_at_the_start.enemies.first_mut() {
        enemy.path_length = 1;
    }
    world_state_game_at_the_start.enemy_count = 1;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);

    for _ in 0..game.settings.enemy_state_ticks {
        if read_world_state_of_game(game.current_scene.as_ref()).is_some_and(|world_state_game| {
            world_state_game.player.lives < game_settings.lives_at_the_start
        }) {
            break;
        }

        run_frames_with_commands(&mut game, &[], 1);
    }

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const EXPECTED_COLLIDER_OF_THE_PLAYER: IRect = IRect {
        x: 18 * METER / 100,
        y: 18 * METER / 100,
        w: 12 * METER / 100,
        h: 12 * METER / 100,
    };
    assert!(
        world_state_game.player.collider == EXPECTED_COLLIDER_OF_THE_PLAYER,
        "the player after an enemy walked into it should stand on its start cell at {EXPECTED_COLLIDER_OF_THE_PLAYER:?}, it stands at {:?}",
        world_state_game.player.collider
    );
}

#[test]
fn scene_assert_that_player_in_blast_goes_back_to_start_cell() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyMoveRight],
        calculate_ticks_of_one_cell_of_player(),
    );

    const CURRENT_TICKS_DROPPING_THE_BOMB: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyDropBomb],
        CURRENT_TICKS_DROPPING_THE_BOMB,
    );
    let ticks_standing_on_the_bomb = usize::try_from(game_settings.bomb_fuse_ticks).unwrap_or(0)
        - CURRENT_TICKS_DROPPING_THE_BOMB;
    run_frames_with_commands(&mut game, &[], ticks_standing_on_the_bomb);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    const EXPECTED_COLLIDER_OF_THE_PLAYER: IRect = IRect {
        x: 18 * METER / 100,
        y: 18 * METER / 100,
        w: 12 * METER / 100,
        h: 12 * METER / 100,
    };
    assert!(
        world_state_game_at_the_end.player.collider == EXPECTED_COLLIDER_OF_THE_PLAYER,
        "the player after the blast hit it should stand in the start cell at {EXPECTED_COLLIDER_OF_THE_PLAYER:?}, it stands at {:?}",
        world_state_game_at_the_end.player.collider
    );
}

#[test]
fn scene_assert_that_player_in_blast_loses_a_life() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyMoveRight],
        calculate_ticks_of_one_cell_of_player(),
    );

    const CURRENT_TICKS_DROPPING_THE_BOMB: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyDropBomb],
        CURRENT_TICKS_DROPPING_THE_BOMB,
    );
    let ticks_standing_on_the_bomb = usize::try_from(game_settings.bomb_fuse_ticks).unwrap_or(0)
        - CURRENT_TICKS_DROPPING_THE_BOMB;
    run_frames_with_commands(&mut game, &[], ticks_standing_on_the_bomb);

    assert!(
        read_world_state_of_game(game.current_scene.as_ref()).is_some(),
        "the world of the test is in the game scene after the last step"
    );

    const EXPECTED_LIVES_LEFT: i32 = 2;
    assert!(
        game.lives_left == EXPECTED_LIVES_LEFT,
        "the lives left after the blast hit the player should be {EXPECTED_LIVES_LEFT}, they are {}",
        game.lives_left
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn scene_assert_that_player_loses_a_life_when_an_enemy_touches_player() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_START_CELL_OF_THE_PLAYER: IVec2 = START_CELL_OF_THE_PLAYER;
    const CURRENT_CELL_OF_THE_PLAYER: IVec2 = IVec2::new(
        CURRENT_START_CELL_OF_THE_PLAYER.x + 1,
        CURRENT_START_CELL_OF_THE_PLAYER.y,
    );
    world_state_game_at_the_start.player = create_player_in_cell(
        CURRENT_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.player.lives = game_settings.lives_at_the_start;

    let collider = calculate_collider_of_size_in_cell(
        IVec2::new(
            CURRENT_CELL_OF_THE_PLAYER.x + 1,
            CURRENT_CELL_OF_THE_PLAYER.y,
        ),
        game.settings.enemy_size,
        TILE_SIZE,
    );

    const CURRENT_PATH_STEP: usize = 0;
    const CURRENT_STATE_TICK: i32 = 0;
    let enemy = Enemy::new(
        EnemyKind::Slime,
        collider,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Moving,
        CURRENT_STATE_TICK,
        CURRENT_PATH_STEP,
        IVec2::new(
            CURRENT_CELL_OF_THE_PLAYER.x + 1,
            CURRENT_CELL_OF_THE_PLAYER.y,
        ),
        game.settings.enemy_max_speed_meters_per_second,
        game.settings.enemy_hits_to_die,
        game.settings.necromancer_spawn_ticks,
    );
    write_at(&mut world_state_game_at_the_start.enemies, 0, enemy);
    if let Some(cell_of_the_path) = world_state_game_at_the_start
        .enemies
        .first_mut()
        .map(|enemy| &mut enemy.path)
        .and_then(|path| path.get_mut(CURRENT_PATH_STEP))
    {
        *cell_of_the_path = IVec2::new(CURRENT_CELL_OF_THE_PLAYER.x, CURRENT_CELL_OF_THE_PLAYER.y);
    }
    if let Some(enemy) = world_state_game_at_the_start.enemies.first_mut() {
        enemy.path_length = 1;
    }
    world_state_game_at_the_start.enemy_count = 1;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);

    for _ in 0..game.settings.enemy_state_ticks {
        if read_world_state_of_game(game.current_scene.as_ref()).is_some_and(|world_state_game| {
            world_state_game.player.lives < game_settings.lives_at_the_start
        }) {
            break;
        }

        run_frames_with_commands(&mut game, &[], 1);
    }

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const EXPECTED_LIVES: i32 = 2;
    assert!(
        world_state_game.player.lives == EXPECTED_LIVES,
        "the lives of the player with 3 lives after an enemy walked into it should be {EXPECTED_LIVES}, they are {}",
        world_state_game.player.lives
    );
}

#[test]
fn scene_assert_that_player_moves_again_after_second_p_key() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_at_the_start.player = create_player_in_cell(
        IVec2::new(CURRENT_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );

    const CURRENT_TICKS_PAUSING: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::RequestPauseOnOff],
        CURRENT_TICKS_PAUSING,
    );

    const CURRENT_TICKS_CONTINUING: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::RequestPauseOnOff, InputCommand::KeyMoveDown],
        CURRENT_TICKS_CONTINUING,
    );

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const CURRENT_Y_AT_THE_START: i32 = 18 * METER / 100;
    let expected_y = CURRENT_Y_AT_THE_START
        + calculate_distance_per_tick(SETTINGS_AT_START.player_max_speed_meters_per_second);
    assert!(
        world_state_game.player.collider.y == expected_y,
        "the y of the player after the game continues should be {expected_y}, it is {}",
        world_state_game.player.collider.y
    );
}

#[test]
fn scene_assert_that_player_moves_one_cell_in_ticks_of_one_cell() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_CELL: IVec2 = IVec2::new(1, 1);
    world_state_game_at_the_start.player = create_player_in_cell(
        CURRENT_CELL,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    let ticks_of_one_cell = calculate_ticks_of_one_cell_of_player();
    run_frames_with_commands(&mut game, &[InputCommand::KeyMoveRight], ticks_of_one_cell);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let place_of_the_player = IVec2::new(
        world_state_game_at_the_end.player.collider.x,
        world_state_game_at_the_end.player.collider.y,
    );

    const EXPECTED_PLACE: IVec2 = IVec2::new(34 * METER / 100, 18 * METER / 100);
    assert!(
        place_of_the_player == EXPECTED_PLACE,
        "the player that held right for the {ticks_of_one_cell} ticks of one cell should stand on the center {EXPECTED_PLACE} of the next cell, it stands on {place_of_the_player}"
    );
}

#[test]
fn scene_assert_that_player_on_door_who_chooses_goes_to_next_level() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);
    game.level = game_settings.level_at_the_start;
    world_state_game_at_the_start.player.lives = game_settings.lives_at_the_start;
    world_state_game_at_the_start.player.bomb_limit = game_settings.bombs_lit_at_a_time;

    const CURRENT_DOOR_CELL: IVec2 =
        IVec2::new(START_CELL_OF_THE_PLAYER.x + 1, START_CELL_OF_THE_PLAYER.y);
    const CURRENT_DOOR_VISIBLE: bool = true;
    world_state_game_at_the_start.level_grid.door =
        Door::new(CURRENT_DOOR_CELL, CURRENT_DOOR_VISIBLE);
    if !walk_onto_door_and_choose_next_level(
        &mut game,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.bombs_lit_at_a_time,
    ) {
        return;
    }

    assert!(
        read_world_state_of_game(game.current_scene.as_ref()).is_some(),
        "the world of the test is in the game scene after the switch"
    );

    const EXPECTED_LEVEL_AFTER_THE_SWITCH: i32 = 2;
    assert!(
        game.level == EXPECTED_LEVEL_AFTER_THE_SWITCH,
        "the level after the player chose the next level should be {EXPECTED_LEVEL_AFTER_THE_SWITCH}, it is {}",
        game.level
    );
}

#[test]
fn scene_assert_that_player_places_bombs_up_to_maximum_and_no_more() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    world_state_game_world_state.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or(0);

    const CURRENT_BOMBS_LIT_AT_A_TIME: usize = BOMB_MAX;
    world_state_game_world_state.player.bomb_limit =
        i32::try_from(CURRENT_BOMBS_LIT_AT_A_TIME).unwrap_or(0);

    const CURRENT_DROPS_TRIED: usize = CURRENT_BOMBS_LIT_AT_A_TIME + 1;
    for drop in 0..CURRENT_DROPS_TRIED {
        if drop > 0 {
            run_frames_with_commands(
                &mut game,
                &[InputCommand::KeyMoveRight],
                calculate_ticks_of_one_cell_of_player(),
            );
        }

        const CURRENT_TICKS_DROPPING_A_BOMB: usize = 1;
        run_frames_with_commands(
            &mut game,
            &[InputCommand::KeyMoveRight, InputCommand::KeyDropBomb],
            CURRENT_TICKS_DROPPING_A_BOMB,
        );
    }

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let (count_and_the_free_slot_of_the_lit_bombs, _free_slot_of_the_lit_bombs) =
        calculate_count_and_free_slot_of_lit_bombs(
            world_state_game_at_the_end
                .bombs
                .get(..world_state_game_at_the_end.bomb_count)
                .unwrap_or(&[]),
        );

    const EXPECTED_LIT_BOMBS: i32 = 8;
    assert!(
        count_and_the_free_slot_of_the_lit_bombs == EXPECTED_LIT_BOMBS,
        "the lit bombs of the world after {CURRENT_DROPS_TRIED} drops on free cells should be {EXPECTED_LIT_BOMBS}, they are {count_and_the_free_slot_of_the_lit_bombs}"
    );
}

#[test]
fn scene_assert_that_player_places_no_second_bomb_on_a_cell_that_holds_one() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);

    const CURRENT_DROPS_ON_THE_CELL: usize = 2;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyDropBomb],
        CURRENT_DROPS_ON_THE_CELL,
    );

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let (count_and_the_free_slot_of_the_lit_bombs, _free_slot_of_the_lit_bombs) =
        calculate_count_and_free_slot_of_lit_bombs(
            world_state_game
                .bombs
                .get(..world_state_game.bomb_count)
                .unwrap_or(&[]),
        );

    const EXPECTED_LIT_BOMBS: i32 = 1;
    assert!(
        count_and_the_free_slot_of_the_lit_bombs == EXPECTED_LIT_BOMBS,
        "the lit bombs of the world after {CURRENT_DROPS_ON_THE_CELL} drops on one cell should be {EXPECTED_LIT_BOMBS}, they are {count_and_the_free_slot_of_the_lit_bombs}"
    );
}

#[test]
fn scene_assert_that_player_stands_still_after_it_finishes_its_move() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_CELL: IVec2 = IVec2::new(1, 1);
    world_state_game_at_the_start.player = create_player_in_cell(
        CURRENT_CELL,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );

    const CURRENT_TICKS_HOLDING_RIGHT: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyMoveRight],
        CURRENT_TICKS_HOLDING_RIGHT,
    );
    run_frames_with_commands(&mut game, &[], calculate_ticks_of_one_cell_of_player());

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    const EXPECTED_VELOCITY: IVec2 = IVec2::new(0, 0);
    assert!(
        world_state_game_at_the_end.player.velocity == EXPECTED_VELOCITY,
        "the velocity of the player that finished its move should be {EXPECTED_VELOCITY}, it is {}",
        world_state_game_at_the_end.player.velocity
    );
}

#[test]
fn scene_assert_that_player_stays_in_place_while_game_is_paused() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_at_the_start.player = create_player_in_cell(
        IVec2::new(CURRENT_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );

    const CURRENT_TICKS_PAUSING: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::RequestPauseOnOff],
        CURRENT_TICKS_PAUSING,
    );

    const CURRENT_PAUSED_TICKS: usize = 3;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyMoveDown],
        CURRENT_PAUSED_TICKS,
    );

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const EXPECTED_PLAYER: IRect = IRect {
        x: 18 * METER / 100,
        y: 18 * METER / 100,
        w: 12 * METER / 100,
        h: 12 * METER / 100,
    };
    assert!(
        world_state_game.player.collider == EXPECTED_PLAYER,
        "the player should stay at {EXPECTED_PLAYER:?} while the game is paused, it is at {:?}",
        world_state_game.player.collider
    );
}

#[test]
fn scene_assert_that_player_steps_down_when_right_is_blocked_and_down_is_held() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_CELL: IVec2 = IVec2::new(1, 1);
    world_state_game_world_state.player = create_player_in_cell(
        CURRENT_CELL,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    const CURRENT_WALL_CELL: IVec2 = IVec2::new(CURRENT_CELL.x + 1, CURRENT_CELL.y);
    if let Some(cell_of_the_solid_wall) = world_state_game_world_state
        .level_grid
        .walls_solid
        .get_mut(world_state_game_world_state.level_grid.wall_solid_count)
    {
        *cell_of_the_solid_wall = CURRENT_WALL_CELL;
    }
    world_state_game_world_state.level_grid.wall_solid_count += 1;

    const CURRENT_TICKS: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyMoveRight, InputCommand::KeyMoveDown],
        CURRENT_TICKS,
    );

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let target_cell_of_the_player = world_state_game_at_the_end.player.target_cell;

    const EXPECTED_TARGET_CELL: IVec2 = IVec2::new(CURRENT_CELL.x, CURRENT_CELL.y + 1);
    assert!(
        target_cell_of_the_player == EXPECTED_TARGET_CELL,
        "the player on the cell {CURRENT_CELL} that holds right and down while the solid wall at the cell {CURRENT_WALL_CELL} blocks the right should step down to the target cell {EXPECTED_TARGET_CELL}, its target cell is {target_cell_of_the_player}"
    );
}

#[test]
fn scene_assert_that_player_steps_right_first_when_right_and_down_are_held() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_CELL: IVec2 = IVec2::new(1, 1);
    world_state_game_world_state.player = create_player_in_cell(
        CURRENT_CELL,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    const CURRENT_TICKS: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyMoveRight, InputCommand::KeyMoveDown],
        CURRENT_TICKS,
    );

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let target_cell_of_the_player = world_state_game_at_the_end.player.target_cell;

    const EXPECTED_TARGET_CELL: IVec2 = IVec2::new(CURRENT_CELL.x + 1, CURRENT_CELL.y);
    assert!(
        target_cell_of_the_player == EXPECTED_TARGET_CELL,
        "the player on the cell {CURRENT_CELL} that holds right and down with both cells free should step right first to the target cell {EXPECTED_TARGET_CELL}, its target cell is {target_cell_of_the_player}"
    );
}

#[test]
fn scene_assert_that_player_turns_back_during_a_move() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_CELL: IVec2 = IVec2::new(1, 1);
    world_state_game_at_the_start.player = create_player_in_cell(
        CURRENT_CELL,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );

    const CURRENT_TICKS_HOLDING_RIGHT: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyMoveRight],
        CURRENT_TICKS_HOLDING_RIGHT,
    );
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyMoveLeft],
        calculate_ticks_of_one_cell_of_player(),
    );

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let place_of_the_player = IVec2::new(
        world_state_game_at_the_end.player.collider.x,
        world_state_game_at_the_end.player.collider.y,
    );

    const EXPECTED_PLACE: IVec2 = IVec2::new(18 * METER / 100, 18 * METER / 100);
    assert!(
        place_of_the_player == EXPECTED_PLACE,
        "the player that held left during its move to the right should stand on the center {EXPECTED_PLACE} of the cell it started from, it stands on {place_of_the_player}"
    );
}

#[test]
fn scene_assert_that_player_walks_down_when_key_is_held() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_at_the_start.player = create_player_in_cell(
        IVec2::new(CURRENT_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    let place_at_the_start = IVec2::new(
        world_state_game_at_the_start.player.collider.x,
        world_state_game_at_the_start.player.collider.y,
    );

    const CURRENT_TICKS: usize = 2;
    run_frames_with_commands(&mut game, &[InputCommand::KeyMoveDown], CURRENT_TICKS);

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let place_of_the_player = IVec2::new(
        world_state_game.player.collider.x,
        world_state_game.player.collider.y,
    );
    let distance_of_the_ticks = i32::try_from(CURRENT_TICKS).unwrap_or(0)
        * calculate_distance_per_tick(game.settings.player_max_speed_meters_per_second);
    let expected_place = place_at_the_start + IVec2::new(0, distance_of_the_ticks);
    assert!(
        place_of_the_player == expected_place,
        "the place of the player after the ticks should be {expected_place}, it is {place_of_the_player}"
    );
}

#[test]
fn scene_assert_that_player_walks_left_when_key_is_held() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_COLUMN: i32 = 2;
    const CURRENT_ROW: i32 = 1;
    world_state_game_at_the_start.player = create_player_in_cell(
        IVec2::new(CURRENT_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    let place_at_the_start = IVec2::new(
        world_state_game_at_the_start.player.collider.x,
        world_state_game_at_the_start.player.collider.y,
    );

    const CURRENT_TICKS: usize = 2;
    run_frames_with_commands(&mut game, &[InputCommand::KeyMoveLeft], CURRENT_TICKS);

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let place_of_the_player = IVec2::new(
        world_state_game.player.collider.x,
        world_state_game.player.collider.y,
    );
    let distance_of_the_ticks = i32::try_from(CURRENT_TICKS).unwrap_or(0)
        * calculate_distance_per_tick(game.settings.player_max_speed_meters_per_second);
    let expected_place = place_at_the_start + IVec2::new(-distance_of_the_ticks, 0);
    assert!(
        place_of_the_player == expected_place,
        "the place of the player after the ticks should be {expected_place}, it is {place_of_the_player}"
    );
}

#[test]
fn scene_assert_that_player_walks_off_bomb_it_dropped() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_CELL: IVec2 = IVec2::new(1, 1);
    world_state_game_at_the_start.player = create_player_in_cell(
        CURRENT_CELL,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );

    const CURRENT_TICKS_DROPPING_THE_BOMB: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyDropBomb],
        CURRENT_TICKS_DROPPING_THE_BOMB,
    );
    let ticks_holding_right = calculate_ticks_of_one_cell_of_player();
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyMoveRight],
        ticks_holding_right,
    );

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let place_of_the_player = IVec2::new(
        world_state_game_at_the_end.player.collider.x,
        world_state_game_at_the_end.player.collider.y,
    );

    const EXPECTED_PLACE: IVec2 = IVec2::new(34 * METER / 100, 18 * METER / 100);
    assert!(
        place_of_the_player == EXPECTED_PLACE,
        "the player that dropped a bomb and held right for the {ticks_holding_right} ticks of one cell should stand on the center {EXPECTED_PLACE} of the next cell, it stands on {place_of_the_player}"
    );
}

#[test]
fn scene_assert_that_player_walks_right_when_key_is_held() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_at_the_start.player = create_player_in_cell(
        IVec2::new(CURRENT_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    let place_at_the_start = IVec2::new(
        world_state_game_at_the_start.player.collider.x,
        world_state_game_at_the_start.player.collider.y,
    );

    const CURRENT_TICKS: usize = 2;
    run_frames_with_commands(&mut game, &[InputCommand::KeyMoveRight], CURRENT_TICKS);

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let place_of_the_player = IVec2::new(
        world_state_game.player.collider.x,
        world_state_game.player.collider.y,
    );
    let distance_of_the_ticks = i32::try_from(CURRENT_TICKS).unwrap_or(0)
        * calculate_distance_per_tick(game.settings.player_max_speed_meters_per_second);
    let expected_place = place_at_the_start + IVec2::new(distance_of_the_ticks, 0);
    assert!(
        place_of_the_player == expected_place,
        "the place of the player after the ticks should be {expected_place}, it is {place_of_the_player}"
    );
}

#[test]
fn scene_assert_that_player_walks_right_while_debug_interface_is_shown() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);

    run_a_frame_with_debug_interface(&mut game, true, 0, IVec2::new(0, 0));
    game.debug_info.ui_started = true;
    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some() && game.debug_enabled,
        "the world of the test is in the game scene with the debug interface shown"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let x_before_the_key = world_state_game.player.collider.x;

    const CURRENT_TICKS: usize = 2;
    run_frames_with_commands(&mut game, &[InputCommand::KeyMoveRight], CURRENT_TICKS);

    let x_after_the_key = read_world_state_of_game(game.current_scene.as_ref())
        .map_or(x_before_the_key, |world_state_game| {
            world_state_game.player.collider.x
        });
    assert!(
        x_after_the_key > x_before_the_key,
        "the player should walk right of {x_before_the_key} while the debug interface shows, it stands at {x_after_the_key}"
    );
}

#[test]
fn scene_assert_that_player_walks_up_when_key_is_held() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 2;
    world_state_game_at_the_start.player = create_player_in_cell(
        IVec2::new(CURRENT_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    let place_at_the_start = IVec2::new(
        world_state_game_at_the_start.player.collider.x,
        world_state_game_at_the_start.player.collider.y,
    );

    const CURRENT_TICKS: usize = 2;
    run_frames_with_commands(&mut game, &[InputCommand::KeyMoveUp], CURRENT_TICKS);

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let place_of_the_player = IVec2::new(
        world_state_game.player.collider.x,
        world_state_game.player.collider.y,
    );
    let distance_of_the_ticks = i32::try_from(CURRENT_TICKS).unwrap_or(0)
        * calculate_distance_per_tick(game.settings.player_max_speed_meters_per_second);
    let expected_place = place_at_the_start + IVec2::new(0, -distance_of_the_ticks);
    assert!(
        place_of_the_player == expected_place,
        "the place of the player after the ticks should be {expected_place}, it is {place_of_the_player}"
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn scene_assert_that_player_who_takes_bomb_pickup_can_drop_one_bomb_more() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    world_state_game_world_state.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or(0);

    const CURRENT_START_CELL_OF_THE_PLAYER: IVec2 = START_CELL_OF_THE_PLAYER;
    const CURRENT_PICKUP_CELL: IVec2 = IVec2::new(
        CURRENT_START_CELL_OF_THE_PLAYER.x + 1,
        CURRENT_START_CELL_OF_THE_PLAYER.y,
    );
    let wall = Wall::new(CURRENT_PICKUP_CELL, true);
    write_at(
        &mut world_state_game_world_state.level_grid.walls_destructible,
        world_state_game_world_state
            .level_grid
            .wall_destructible_count,
        wall,
    );
    world_state_game_world_state
        .level_grid
        .wall_destructible_count += 1;

    const CURRENT_PICKUP_VISIBLE: bool = false;
    let pickup = Pickup::new(
        PickupKind::Bomb,
        CURRENT_PICKUP_CELL,
        CURRENT_PICKUP_VISIBLE,
    );
    write_at(
        &mut world_state_game_world_state.level_grid.pickups,
        world_state_game_world_state.level_grid.pickup_count,
        pickup,
    );
    world_state_game_world_state.level_grid.pickup_count += 1;

    let cell_of_the_bomb = IVec2::new(
        CURRENT_PICKUP_CELL.x + game_settings.blast_tiles,
        CURRENT_PICKUP_CELL.y,
    );

    const CURRENT_FUSE_TICK: i32 = 1;
    let bomb = Bomb::new(cell_of_the_bomb, CURRENT_FUSE_TICK, true);
    write_at(
        &mut world_state_game_world_state.bombs,
        world_state_game_world_state.bomb_count,
        bomb,
    );
    world_state_game_world_state.bomb_count += 1;

    const CURRENT_STEPS_UNTIL_THE_BLAST: i32 = CURRENT_FUSE_TICK;
    run_frames_with_commands(
        &mut game,
        &[],
        usize::try_from(CURRENT_STEPS_UNTIL_THE_BLAST).unwrap_or(0),
    );
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyMoveRight],
        calculate_ticks_of_one_cell_of_player(),
    );

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    const EXPECTED_BOMB_LIMIT: i32 = 2;
    assert!(
        world_state_game_at_the_end.player.bomb_limit == EXPECTED_BOMB_LIMIT,
        "the bomb limit of the player with a limit of 1 who walked onto the bomb pickup should be {EXPECTED_BOMB_LIMIT}, it is {}",
        world_state_game_at_the_end.player.bomb_limit
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn scene_assert_that_player_who_takes_life_pickup_gets_one_life_more() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    world_state_game_world_state.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or(0);

    const CURRENT_START_CELL_OF_THE_PLAYER: IVec2 = START_CELL_OF_THE_PLAYER;
    const CURRENT_PICKUP_CELL: IVec2 = IVec2::new(
        CURRENT_START_CELL_OF_THE_PLAYER.x + 1,
        CURRENT_START_CELL_OF_THE_PLAYER.y,
    );
    let wall = Wall::new(CURRENT_PICKUP_CELL, true);
    write_at(
        &mut world_state_game_world_state.level_grid.walls_destructible,
        world_state_game_world_state
            .level_grid
            .wall_destructible_count,
        wall,
    );
    world_state_game_world_state
        .level_grid
        .wall_destructible_count += 1;

    const CURRENT_PICKUP_VISIBLE: bool = false;
    let pickup = Pickup::new(
        PickupKind::Life,
        CURRENT_PICKUP_CELL,
        CURRENT_PICKUP_VISIBLE,
    );
    write_at(
        &mut world_state_game_world_state.level_grid.pickups,
        world_state_game_world_state.level_grid.pickup_count,
        pickup,
    );
    world_state_game_world_state.level_grid.pickup_count += 1;

    let cell_of_the_bomb = IVec2::new(
        CURRENT_PICKUP_CELL.x + game_settings.blast_tiles,
        CURRENT_PICKUP_CELL.y,
    );

    const CURRENT_FUSE_TICK: i32 = 1;
    let bomb = Bomb::new(cell_of_the_bomb, CURRENT_FUSE_TICK, true);
    write_at(
        &mut world_state_game_world_state.bombs,
        world_state_game_world_state.bomb_count,
        bomb,
    );
    world_state_game_world_state.bomb_count += 1;

    const CURRENT_STEPS_UNTIL_THE_BLAST: i32 = CURRENT_FUSE_TICK;
    run_frames_with_commands(
        &mut game,
        &[],
        usize::try_from(CURRENT_STEPS_UNTIL_THE_BLAST).unwrap_or(0),
    );
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyMoveRight],
        calculate_ticks_of_one_cell_of_player(),
    );

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    const EXPECTED_LIVES: i32 = 4;
    assert!(
        world_state_game_at_the_end.player.lives == EXPECTED_LIVES,
        "the lives of the player with 3 lives who walked onto the life pickup should be {EXPECTED_LIVES}, they are {}",
        world_state_game_at_the_end.player.lives
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn scene_assert_that_restart_clears_lost_game() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );

    const CURRENT_LIVES_OF_THE_PLAYER: i32 = 1;
    world_state_game_at_the_start.player.lives = CURRENT_LIVES_OF_THE_PLAYER;

    let collider = calculate_collider_of_size_in_cell(
        IVec2::new(START_CELL_OF_THE_PLAYER.x + 1, START_CELL_OF_THE_PLAYER.y),
        game.settings.enemy_size,
        TILE_SIZE,
    );

    const CURRENT_PATH_STEP: usize = 0;
    const CURRENT_STATE_TICK: i32 = 0;
    let enemy = Enemy::new(
        EnemyKind::Slime,
        collider,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Moving,
        CURRENT_STATE_TICK,
        CURRENT_PATH_STEP,
        IVec2::new(START_CELL_OF_THE_PLAYER.x + 1, START_CELL_OF_THE_PLAYER.y),
        game.settings.enemy_max_speed_meters_per_second,
        game.settings.enemy_hits_to_die,
        game.settings.necromancer_spawn_ticks,
    );
    write_at(&mut world_state_game_at_the_start.enemies, 0, enemy);
    if let Some(cell_of_the_path) = world_state_game_at_the_start
        .enemies
        .first_mut()
        .map(|enemy| &mut enemy.path)
        .and_then(|path| path.get_mut(CURRENT_PATH_STEP))
    {
        *cell_of_the_path = IVec2::new(START_CELL_OF_THE_PLAYER.x, START_CELL_OF_THE_PLAYER.y);
    }
    if let Some(enemy) = world_state_game_at_the_start.enemies.first_mut() {
        enemy.path_length = 1;
    }
    world_state_game_at_the_start.enemy_count = 1;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);

    for _ in 0..game.settings.enemy_state_ticks {
        if read_world_state_of_game(game.current_scene.as_ref()).is_some_and(|world_state_game| {
            world_state_game.player.lives < CURRENT_LIVES_OF_THE_PLAYER
        }) {
            break;
        }

        run_frames_with_commands(&mut game, &[], 1);
    }

    let world_state_game_before_the_switch = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_before_the_switch.is_some(),
        "the world of the test is in the game scene before the switch"
    );
    let Some(world_state_game_before_the_switch) = world_state_game_before_the_switch else {
        return;
    };

    assert!(
        world_state_game_before_the_switch.enemy_count == 1,
        "the world before the restart holds the 1 enemy of the test"
    );

    const EXPECTED_LEVEL_OUTCOME_BEFORE_THE_RESTART: LevelOutcomeKind = LevelOutcomeKind::Lost;
    assert!(
        game.level_outcome == EXPECTED_LEVEL_OUTCOME_BEFORE_THE_RESTART,
        "the game is lost before the restart"
    );

    const CURRENT_STEPS_CHOOSING_RESTART: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyChoose],
        CURRENT_STEPS_CHOOSING_RESTART,
    );

    assert!(
        read_world_state_of_game(game.current_scene.as_ref()).is_some(),
        "the world of the test is in the game scene after the switch"
    );

    const EXPECTED_LEVEL_OUTCOME_AFTER_THE_RESTART: LevelOutcomeKind = LevelOutcomeKind::None;
    assert!(
        game.level_outcome == EXPECTED_LEVEL_OUTCOME_AFTER_THE_RESTART,
        "the level outcome after the restart should be {EXPECTED_LEVEL_OUTCOME_AFTER_THE_RESTART:?}, it is {:?}",
        game.level_outcome
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn scene_assert_that_restart_gives_player_lives_at_start_again() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );

    const CURRENT_LIVES_OF_THE_PLAYER: i32 = 1;
    world_state_game_at_the_start.player.lives = CURRENT_LIVES_OF_THE_PLAYER;

    let collider = calculate_collider_of_size_in_cell(
        IVec2::new(START_CELL_OF_THE_PLAYER.x + 1, START_CELL_OF_THE_PLAYER.y),
        game.settings.enemy_size,
        TILE_SIZE,
    );

    const CURRENT_PATH_STEP: usize = 0;
    const CURRENT_STATE_TICK: i32 = 0;
    let enemy = Enemy::new(
        EnemyKind::Slime,
        collider,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Moving,
        CURRENT_STATE_TICK,
        CURRENT_PATH_STEP,
        IVec2::new(START_CELL_OF_THE_PLAYER.x + 1, START_CELL_OF_THE_PLAYER.y),
        game.settings.enemy_max_speed_meters_per_second,
        game.settings.enemy_hits_to_die,
        game.settings.necromancer_spawn_ticks,
    );
    write_at(&mut world_state_game_at_the_start.enemies, 0, enemy);
    if let Some(cell_of_the_path) = world_state_game_at_the_start
        .enemies
        .first_mut()
        .map(|enemy| &mut enemy.path)
        .and_then(|path| path.get_mut(CURRENT_PATH_STEP))
    {
        *cell_of_the_path = IVec2::new(START_CELL_OF_THE_PLAYER.x, START_CELL_OF_THE_PLAYER.y);
    }
    if let Some(enemy) = world_state_game_at_the_start.enemies.first_mut() {
        enemy.path_length = 1;
    }
    world_state_game_at_the_start.enemy_count = 1;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);

    for _ in 0..game.settings.enemy_state_ticks {
        if read_world_state_of_game(game.current_scene.as_ref()).is_some_and(|world_state_game| {
            world_state_game.player.lives < CURRENT_LIVES_OF_THE_PLAYER
        }) {
            break;
        }

        run_frames_with_commands(&mut game, &[], 1);
    }

    let world_state_game_before_the_switch = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_before_the_switch.is_some(),
        "the world of the test is in the game scene before the switch"
    );
    let Some(world_state_game_before_the_switch) = world_state_game_before_the_switch else {
        return;
    };

    assert!(
        world_state_game_before_the_switch.enemy_count == 1,
        "the world before the restart holds the 1 enemy of the test"
    );

    const EXPECTED_LEVEL_OUTCOME_BEFORE_THE_RESTART: LevelOutcomeKind = LevelOutcomeKind::Lost;
    assert!(
        game.level_outcome == EXPECTED_LEVEL_OUTCOME_BEFORE_THE_RESTART,
        "the game is lost before the restart"
    );

    const CURRENT_STEPS_CHOOSING_RESTART: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyChoose],
        CURRENT_STEPS_CHOOSING_RESTART,
    );

    assert!(
        read_world_state_of_game(game.current_scene.as_ref()).is_some(),
        "the world of the test is in the game scene after the switch"
    );

    const EXPECTED_LIVES_LEFT: i32 = 3;
    assert!(
        game.lives_left == EXPECTED_LIVES_LEFT,
        "the lives left after the restart should be {EXPECTED_LIVES_LEFT}, they are {}",
        game.lives_left
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test follows the Odin test step by step"
)]
fn scene_assert_that_restart_sets_up_enemies_of_start_level() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );

    const CURRENT_LIVES_OF_THE_PLAYER: i32 = 1;
    world_state_game_at_the_start.player.lives = CURRENT_LIVES_OF_THE_PLAYER;

    let collider = calculate_collider_of_size_in_cell(
        IVec2::new(START_CELL_OF_THE_PLAYER.x + 1, START_CELL_OF_THE_PLAYER.y),
        game.settings.enemy_size,
        TILE_SIZE,
    );

    const CURRENT_PATH_STEP: usize = 0;
    const CURRENT_STATE_TICK: i32 = 0;
    let enemy = Enemy::new(
        EnemyKind::Slime,
        collider,
        IVec2::new(0, 0),
        true,
        0,
        EnemyStateKind::Moving,
        CURRENT_STATE_TICK,
        CURRENT_PATH_STEP,
        IVec2::new(START_CELL_OF_THE_PLAYER.x + 1, START_CELL_OF_THE_PLAYER.y),
        game.settings.enemy_max_speed_meters_per_second,
        game.settings.enemy_hits_to_die,
        game.settings.necromancer_spawn_ticks,
    );
    write_at(&mut world_state_game_at_the_start.enemies, 0, enemy);
    if let Some(cell_of_the_path) = world_state_game_at_the_start
        .enemies
        .first_mut()
        .map(|enemy| &mut enemy.path)
        .and_then(|path| path.get_mut(CURRENT_PATH_STEP))
    {
        *cell_of_the_path = IVec2::new(START_CELL_OF_THE_PLAYER.x, START_CELL_OF_THE_PLAYER.y);
    }
    if let Some(enemy) = world_state_game_at_the_start.enemies.first_mut() {
        enemy.path_length = 1;
    }
    world_state_game_at_the_start.enemy_count = 1;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);

    for _ in 0..game.settings.enemy_state_ticks {
        if read_world_state_of_game(game.current_scene.as_ref()).is_some_and(|world_state_game| {
            world_state_game.player.lives < CURRENT_LIVES_OF_THE_PLAYER
        }) {
            break;
        }

        run_frames_with_commands(&mut game, &[], 1);
    }

    let world_state_game_before_the_switch = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_before_the_switch.is_some(),
        "the world of the test is in the game scene before the switch"
    );
    let Some(world_state_game_before_the_switch) = world_state_game_before_the_switch else {
        return;
    };

    assert!(
        world_state_game_before_the_switch.enemy_count == 1,
        "the world before the restart holds the 1 enemy of the test"
    );

    const EXPECTED_LEVEL_OUTCOME_BEFORE_THE_RESTART: LevelOutcomeKind = LevelOutcomeKind::Lost;
    assert!(
        game.level_outcome == EXPECTED_LEVEL_OUTCOME_BEFORE_THE_RESTART,
        "the game is lost before the restart"
    );

    const CURRENT_STEPS_CHOOSING_RESTART: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::KeyChoose],
        CURRENT_STEPS_CHOOSING_RESTART,
    );

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the switch"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    const EXPECTED_ENEMY_COUNT: usize = 1;
    assert!(
        world_state_game_at_the_end.enemy_count == EXPECTED_ENEMY_COUNT,
        "the enemies of the world after the restart should be the {EXPECTED_ENEMY_COUNT} of the start level, they are {}",
        world_state_game_at_the_end.enemy_count
    );
}

#[test]
fn scene_assert_that_second_f12_shows_camera_that_follows_player_after_debug_camera_moved() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    game.debug_enabled = false;

    run_a_frame_with_debug_interface(&mut game, true, 0, IVec2::new(0, 0));

    const CURRENT_WHEEL_NOTCHES: i32 = 2;
    run_a_frame_with_debug_interface(&mut game, false, CURRENT_WHEEL_NOTCHES, IVec2::new(0, 0));

    const CURRENT_DRAG: IVec2 = IVec2::new(20, 10);
    run_a_frame_with_debug_interface(&mut game, false, 0, CURRENT_DRAG);
    run_a_frame_with_debug_interface(&mut game, true, 0, IVec2::new(0, 0));

    let camera = determine_view_camera_based_on_debug_info(
        game.debug_enabled,
        game.debug_info.debug_camera,
        game.camera,
        game.current_scene.as_ref(),
    );

    const EXPECTED_CAMERA_OF_THE_VIEW: Camera2D = Camera2D {
        corner: IVec2::new(-10, -4),
        zoom_factor: 1.2,
    };
    assert!(
        camera == EXPECTED_CAMERA_OF_THE_VIEW,
        "the view after the second F12 should show the camera that follows the player, {EXPECTED_CAMERA_OF_THE_VIEW:?}, it shows {camera:?}"
    );
}

#[test]
fn scene_assert_that_second_p_key_continues_world_of_game_screen() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    const CURRENT_COLUMN: i32 = 1;
    const CURRENT_ROW: i32 = 1;
    world_state_game_at_the_start.player = create_player_in_cell(
        IVec2::new(CURRENT_COLUMN, CURRENT_ROW),
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );

    const CURRENT_TICKS_PAUSING: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::RequestPauseOnOff],
        CURRENT_TICKS_PAUSING,
    );

    const CURRENT_TICKS_CONTINUING: usize = 1;
    run_frames_with_commands(
        &mut game,
        &[InputCommand::RequestPauseOnOff, InputCommand::KeyMoveDown],
        CURRENT_TICKS_CONTINUING,
    );

    assert!(
        read_world_state_of_game(game.current_scene.as_ref()).is_some(),
        "the world of the test is in the game scene after the last step"
    );

    const EXPECTED_PAUSE: PauseKind = PauseKind::None;
    assert!(
        game.pause == EXPECTED_PAUSE,
        "the pause of the game state after the second p key should be {EXPECTED_PAUSE:?}, it is {:?}",
        game.pause
    );
}

#[test]
fn scene_assert_that_skeleton_chases_player_within_its_range() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.level_grid.pickup_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);

    const CURRENT_CELL_OF_THE_SKELETON: IVec2 = IVec2::new(5, 1);
    write_at(
        &mut world_state_game_at_the_start.enemies,
        0,
        create_enemy_in_cell(
            EnemyKind::Skeleton,
            CURRENT_CELL_OF_THE_SKELETON,
            game.settings.enemy_size,
            game.settings.enemy_max_speed_meters_per_second,
            game.settings.enemy_hits_to_die,
            game.settings.necromancer_spawn_ticks,
            TILE_SIZE,
        ),
    );
    world_state_game_at_the_start.enemy_count = 1;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or(0);

    run_frames_until_first_enemy_holds_a_path(&mut game);

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let path_length = world_state_game
        .enemies
        .first()
        .map_or(0, |enemy| enemy.path_length);
    assert!(
        path_length > 0,
        "the skeleton should hold a path after its idle time, its path holds {path_length} cells"
    );

    let last_cell_of_the_path = world_state_game
        .enemies
        .first()
        .map(|enemy| &enemy.path)
        .and_then(|path| path.get(path_length - 1))
        .copied()
        .unwrap_or_default();

    const EXPECTED_LAST_CELL: IVec2 = IVec2::new(1, 1);
    assert!(
        last_cell_of_the_path == EXPECTED_LAST_CELL,
        "the path of a skeleton 4 cells from the player should end on the cell of the player {EXPECTED_LAST_CELL}, it ends on {last_cell_of_the_path}"
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test sets up the world and runs two blasts step by step"
)]
fn scene_assert_that_skeleton_dies_after_a_second_blast() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_CELL_OF_THE_PLAYER: IVec2 = START_CELL_OF_THE_PLAYER;
    world_state_game_world_state.player = create_player_in_cell(
        CURRENT_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    const CURRENT_CELL_OF_THE_SKELETON: IVec2 = IVec2::new(5, 1);
    write_at(
        &mut world_state_game_world_state.enemies,
        world_state_game_world_state.enemy_count,
        create_enemy_in_cell(
            EnemyKind::Skeleton,
            CURRENT_CELL_OF_THE_SKELETON,
            game_settings.enemy_size,
            game_settings.enemy_max_speed_meters_per_second,
            game_settings.enemy_hits_to_die,
            game_settings.necromancer_spawn_ticks,
            TILE_SIZE,
        ),
    );
    world_state_game_world_state.enemy_count += 1;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    const CURRENT_BOMB_CELL: IVec2 = IVec2::new(
        CURRENT_CELL_OF_THE_SKELETON.x + 2,
        CURRENT_CELL_OF_THE_SKELETON.y,
    );
    const CURRENT_FUSE_TICK: i32 = 1;
    let first_bomb = Bomb::new(CURRENT_BOMB_CELL, CURRENT_FUSE_TICK, true);
    write_at(
        &mut world_state_game_world_state.bombs,
        world_state_game_world_state.bomb_count,
        first_bomb,
    );
    world_state_game_world_state.bomb_count += 1;

    const CURRENT_TICKS_OF_A_BLAST: usize = 1;
    run_frames_with_commands(&mut game, &[], CURRENT_TICKS_OF_A_BLAST);

    let world_state_game_after_the_first_blast =
        read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_after_the_first_blast.is_some(),
        "the world of the test is in the game scene after the first blast"
    );
    let Some(world_state_game_after_the_first_blast) = world_state_game_after_the_first_blast
    else {
        return;
    };

    let alive_after_the_first_blast = world_state_game_after_the_first_blast
        .enemies
        .first()
        .is_some_and(|enemy| enemy.alive);

    const EXPECTED_ALIVE_AFTER_THE_FIRST_BLAST: bool = true;
    assert!(
        alive_after_the_first_blast == EXPECTED_ALIVE_AFTER_THE_FIRST_BLAST,
        "the skeleton at the cell {CURRENT_CELL_OF_THE_SKELETON} after the first blast should be alive: {EXPECTED_ALIVE_AFTER_THE_FIRST_BLAST}, it is {alive_after_the_first_blast}"
    );

    let second_bomb = Bomb::new(CURRENT_BOMB_CELL, CURRENT_FUSE_TICK, true);
    write_at(
        &mut world_state_game_after_the_first_blast.bombs,
        world_state_game_after_the_first_blast.bomb_count,
        second_bomb,
    );
    world_state_game_after_the_first_blast.bomb_count += 1;

    run_frames_with_commands(&mut game, &[], CURRENT_TICKS_OF_A_BLAST);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let alive_after_the_second_blast = world_state_game_at_the_end
        .enemies
        .first()
        .is_none_or(|enemy| enemy.alive);

    const EXPECTED_ALIVE_AFTER_THE_SECOND_BLAST: bool = false;
    assert!(
        alive_after_the_second_blast == EXPECTED_ALIVE_AFTER_THE_SECOND_BLAST,
        "the skeleton at the cell {CURRENT_CELL_OF_THE_SKELETON} after the second blast should be alive: {EXPECTED_ALIVE_AFTER_THE_SECOND_BLAST}, it is {alive_after_the_second_blast}"
    );
}

#[test]
fn scene_assert_that_skeleton_does_not_chase_player_outside_its_range() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_CELL_OF_THE_PLAYER: IVec2 = START_CELL_OF_THE_PLAYER;
    world_state_game_world_state.player = create_player_in_cell(
        CURRENT_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    const CURRENT_LEVEL_SIZE: IVec2 = IVec2::new(
        LEVEL_SIZE_AT_THE_START.x + LEVEL_GROWTH_CELLS,
        LEVEL_SIZE_AT_THE_START.y,
    );
    world_state_game_world_state.level_grid.level_size = CURRENT_LEVEL_SIZE;

    const CURRENT_SKELETON_CHASE_RANGE_CELLS: i32 = 10;
    const CURRENT_CELL_OF_THE_SKELETON: IVec2 = IVec2::new(
        CURRENT_CELL_OF_THE_PLAYER.x + CURRENT_SKELETON_CHASE_RANGE_CELLS + 1,
        CURRENT_CELL_OF_THE_PLAYER.y,
    );
    write_at(
        &mut world_state_game_world_state.enemies,
        world_state_game_world_state.enemy_count,
        create_enemy_in_cell(
            EnemyKind::Skeleton,
            CURRENT_CELL_OF_THE_SKELETON,
            game_settings.enemy_size,
            game_settings.enemy_max_speed_meters_per_second,
            game_settings.enemy_hits_to_die,
            game_settings.necromancer_spawn_ticks,
            TILE_SIZE,
        ),
    );
    world_state_game_world_state.enemy_count += 1;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    run_frames_until_first_enemy_holds_a_path(&mut game);

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let path_length = world_state_game
        .enemies
        .first()
        .map_or(0, |enemy| enemy.path_length);
    assert!(
        path_length > 0,
        "the skeleton should hold a path after its idle time, its path holds {path_length} cells"
    );

    let last_cell_of_the_path = world_state_game
        .enemies
        .first()
        .map(|enemy| &enemy.path)
        .and_then(|path| path.get(path_length.saturating_sub(1)))
        .copied()
        .unwrap_or_default();
    let the_path_ends_on_the_player = last_cell_of_the_path == CURRENT_CELL_OF_THE_PLAYER;

    const EXPECTED_THE_PATH_ENDS_ON_THE_PLAYER: bool = false;
    assert!(
        the_path_ends_on_the_player == EXPECTED_THE_PATH_ENDS_ON_THE_PLAYER,
        "that the path of a skeleton at the cell {CURRENT_CELL_OF_THE_SKELETON}, more than {CURRENT_SKELETON_CHASE_RANGE_CELLS} cells from the player at the cell {CURRENT_CELL_OF_THE_PLAYER}, ends on the cell of the player should be {EXPECTED_THE_PATH_ENDS_ON_THE_PLAYER}, it is {the_path_ends_on_the_player}: the path ends on {last_cell_of_the_path}"
    );
}

#[test]
fn scene_assert_that_skeleton_survives_one_blast() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_CELL_OF_THE_PLAYER: IVec2 = START_CELL_OF_THE_PLAYER;
    world_state_game_world_state.player = create_player_in_cell(
        CURRENT_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    const CURRENT_CELL_OF_THE_SKELETON: IVec2 = IVec2::new(5, 1);
    write_at(
        &mut world_state_game_world_state.enemies,
        world_state_game_world_state.enemy_count,
        create_enemy_in_cell(
            EnemyKind::Skeleton,
            CURRENT_CELL_OF_THE_SKELETON,
            game_settings.enemy_size,
            game_settings.enemy_max_speed_meters_per_second,
            game_settings.enemy_hits_to_die,
            game_settings.necromancer_spawn_ticks,
            TILE_SIZE,
        ),
    );
    world_state_game_world_state.enemy_count += 1;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    const CURRENT_BOMB_CELL: IVec2 = IVec2::new(
        CURRENT_CELL_OF_THE_SKELETON.x + 2,
        CURRENT_CELL_OF_THE_SKELETON.y,
    );
    const CURRENT_FUSE_TICK: i32 = 1;
    let bomb = Bomb::new(CURRENT_BOMB_CELL, CURRENT_FUSE_TICK, true);
    write_at(
        &mut world_state_game_world_state.bombs,
        world_state_game_world_state.bomb_count,
        bomb,
    );
    world_state_game_world_state.bomb_count += 1;

    const CURRENT_TICKS: usize = 1;
    run_frames_with_commands(&mut game, &[], CURRENT_TICKS);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let alive_of_the_skeleton = world_state_game_at_the_end
        .enemies
        .first()
        .is_some_and(|enemy| enemy.alive);

    const EXPECTED_ALIVE: bool = true;
    assert!(
        alive_of_the_skeleton == EXPECTED_ALIVE,
        "the skeleton at the cell {CURRENT_CELL_OF_THE_SKELETON} after one blast of the bomb at the cell {CURRENT_BOMB_CELL} should be alive: {EXPECTED_ALIVE}, it is {alive_of_the_skeleton}"
    );

    let hits_left_of_the_skeleton = world_state_game_at_the_end
        .enemies
        .first()
        .map_or_default(|enemy| enemy.hits_left);

    const EXPECTED_HITS_LEFT: i32 = 1;
    assert!(
        hits_left_of_the_skeleton == EXPECTED_HITS_LEFT,
        "the hits left of a skeleton that dies after {} hits should be {EXPECTED_HITS_LEFT} after one blast, they are {hits_left_of_the_skeleton}",
        read_of_enemy_kind(&game_settings.enemy_hits_to_die, EnemyKind::Skeleton)
    );
}

#[test]
fn scene_assert_that_start_level_allows_one_bomb_at_a_time() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    drop_bomb_walk_one_cell_and_drop_again(&mut game);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let (count_and_the_free_slot_of_the_lit_bombs, _free_slot_of_the_lit_bombs) =
        calculate_count_and_free_slot_of_lit_bombs(
            world_state_game_at_the_end
                .bombs
                .get(..world_state_game_at_the_end.bomb_count)
                .unwrap_or(&[]),
        );

    const EXPECTED_LIT_BOMBS: i32 = 1;
    assert!(
        count_and_the_free_slot_of_the_lit_bombs == EXPECTED_LIT_BOMBS,
        "the lit bombs of the world at the start level after a drop, a walk of one cell and a second drop should be {EXPECTED_LIT_BOMBS}, they are {count_and_the_free_slot_of_the_lit_bombs}"
    );
}

#[test]
fn scene_assert_that_start_level_has_one_enemy() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    drop_bomb_walk_one_cell_and_drop_again(&mut game);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    const EXPECTED_ENEMY_COUNT: usize = 1;
    assert!(
        world_state_game_at_the_end.enemy_count == EXPECTED_ENEMY_COUNT,
        "the enemies of the world of a new game at the start level should be {EXPECTED_ENEMY_COUNT}, they are {}",
        world_state_game_at_the_end.enemy_count
    );
}

#[test]
fn scene_assert_that_two_blasts_in_one_tick_kill_a_skeleton() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    if !set_up_a_new_game_of_the_test(&mut game, game_settings) {
        return;
    }

    let world_state_game_world_state = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_world_state.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_world_state) = world_state_game_world_state else {
        return;
    };

    const CURRENT_CELL_OF_THE_PLAYER: IVec2 = START_CELL_OF_THE_PLAYER;
    world_state_game_world_state.player = create_player_in_cell(
        CURRENT_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game_world_state.level_grid.wall_solid_count = 0;
    world_state_game_world_state
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_world_state.enemy_count = 0;
    world_state_game_world_state.level_grid.pickup_count = 0;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    const CURRENT_CELL_OF_THE_SKELETON: IVec2 = IVec2::new(5, 1);
    write_at(
        &mut world_state_game_world_state.enemies,
        world_state_game_world_state.enemy_count,
        create_enemy_in_cell(
            EnemyKind::Skeleton,
            CURRENT_CELL_OF_THE_SKELETON,
            game_settings.enemy_size,
            game_settings.enemy_max_speed_meters_per_second,
            game_settings.enemy_hits_to_die,
            game_settings.necromancer_spawn_ticks,
            TILE_SIZE,
        ),
    );
    world_state_game_world_state.enemy_count += 1;
    world_state_game_world_state.enemies_alive =
        i32::try_from(world_state_game_world_state.enemy_count).unwrap_or_default();

    const CURRENT_CELLS_OF_THE_BOMBS: [IVec2; 2] = [
        IVec2::new(
            CURRENT_CELL_OF_THE_SKELETON.x + 2,
            CURRENT_CELL_OF_THE_SKELETON.y,
        ),
        IVec2::new(
            CURRENT_CELL_OF_THE_SKELETON.x,
            CURRENT_CELL_OF_THE_SKELETON.y + 2,
        ),
    ];
    for (index_of_the_bomb, cell_of_the_bomb) in CURRENT_CELLS_OF_THE_BOMBS.iter().enumerate() {
        const CURRENT_FUSE_TICKS_LEFT: i32 = 1;
        write_at(
            &mut world_state_game_world_state.bombs,
            index_of_the_bomb,
            Bomb::new(*cell_of_the_bomb, CURRENT_FUSE_TICKS_LEFT, true),
        );
    }
    world_state_game_world_state.bomb_count = CURRENT_CELLS_OF_THE_BOMBS.len();

    const CURRENT_TICKS: usize = 1;
    run_frames_with_commands(&mut game, &[], CURRENT_TICKS);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let explosions_in_the_tick = world_state_game_at_the_end.explosion_count;
    assert!(
        explosions_in_the_tick == CURRENT_CELLS_OF_THE_BOMBS.len(),
        "both bombs whose blasts cover the skeleton explode in the same tick, {explosions_in_the_tick} of {} explode",
        CURRENT_CELLS_OF_THE_BOMBS.len()
    );

    let alive_of_the_skeleton = world_state_game_at_the_end
        .enemies
        .first()
        .is_none_or(|enemy| enemy.alive);

    const EXPECTED_ALIVE: bool = false;
    assert!(
        alive_of_the_skeleton == EXPECTED_ALIVE,
        "a skeleton that dies after {} hits, at the cell {CURRENT_CELL_OF_THE_SKELETON}, whom two blasts hit in one tick should be alive: {EXPECTED_ALIVE}, it is {alive_of_the_skeleton}",
        read_of_enemy_kind(&game_settings.enemy_hits_to_die, EnemyKind::Skeleton)
    );
}

#[test]
fn scene_assert_that_two_hits_in_one_tick_take_one_life() {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    let level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        game_settings.bombs_lit_at_a_time,
        game_settings.enemies_per_level,
        game_settings.enemy_hits_to_die,
        game_settings.enemy_max_speed_meters_per_second,
        game_settings.enemy_size,
        game_settings.level_at_the_start,
        game_settings.lives_at_the_start,
        game_settings.necromancer_spawn_ticks,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
        game_settings.seed,
        game_settings.level_at_the_start,
        false,
    );
    assert!(level_set_up, "the level of a new game is set up");

    let world_state_game = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const CURRENT_CELL_OF_THE_PLAYER: IVec2 = IVec2::new(1, 1);
    world_state_game.player = create_player_in_cell(
        CURRENT_CELL_OF_THE_PLAYER,
        game_settings.bombs_lit_at_a_time,
        game_settings.lives_at_the_start,
        game_settings.player_max_speed_meters_per_second,
        game_settings.player_size,
    );
    world_state_game.level_grid.wall_solid_count = 0;
    world_state_game.level_grid.wall_destructible_count = 0;
    world_state_game.enemy_count = 0;
    world_state_game.level_grid.pickup_count = 0;
    world_state_game.enemies_alive = i32::try_from(world_state_game.enemy_count).unwrap_or(0);

    const CURRENT_CELLS_OF_THE_BOMBS: [IVec2; 2] = [IVec2::new(2, 1), IVec2::new(1, 2)];
    for (index_of_the_bomb, cell_of_the_bomb) in CURRENT_CELLS_OF_THE_BOMBS.iter().enumerate() {
        const CURRENT_FUSE_TICKS_LEFT: i32 = 1;
        write_at(
            &mut world_state_game.bombs,
            index_of_the_bomb,
            Bomb::new(*cell_of_the_bomb, CURRENT_FUSE_TICKS_LEFT, true),
        );
    }
    world_state_game.bomb_count = CURRENT_CELLS_OF_THE_BOMBS.len();

    const CURRENT_TICKS: usize = 1;
    run_frames_with_commands(&mut game, &[], CURRENT_TICKS);

    let world_state_game_at_the_end = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_at_the_end.is_some(),
        "the world of the test is in the game scene after the last step"
    );
    let Some(world_state_game_at_the_end) = world_state_game_at_the_end else {
        return;
    };

    let explosions_in_the_tick = world_state_game_at_the_end.explosion_count;
    assert!(
        explosions_in_the_tick == CURRENT_CELLS_OF_THE_BOMBS.len(),
        "both bombs whose blasts cover the player explode in the same tick, {explosions_in_the_tick} of {} explode",
        CURRENT_CELLS_OF_THE_BOMBS.len()
    );

    let lives_after_the_blasts = world_state_game_at_the_end.player.lives;

    const EXPECTED_LIVES: i32 = 2;
    assert!(
        lives_after_the_blasts == EXPECTED_LIVES,
        "the player of 3 lives whom two blasts hit in one tick should have {EXPECTED_LIVES} lives, it has {lives_after_the_blasts}"
    );
}

use fenrir_utils::ai::{calculate_count_cells_grid, get_cell_index};
use fenrir_utils::math::{METER, calculate_cell_under_collider};
use fenrir_utils::physics::check_collision_recs;
use fenrir_utils::types::{Camera2D, IRect};
use glam::IVec2;

use crate::core_entities::{Door, create_player_in_cell};
use crate::core_game_info::{GameInfo, LevelOutcomeKind, MusicRequestKind, PauseKind};
use crate::core_game_settings::SETTINGS_AT_START;
use crate::core_input::InputCommand;
use crate::core_scenes::SceneKind;
use crate::scene_game::{
    CellBlockingKind, ENEMIES_PER_LEVEL_MAX, LEVEL_CELL_MAX, LevelCell, START_CELL_OF_THE_PLAYER,
    calculate_blocking_and_walkable_cells_of_level, is_collider_on_place_in_cell,
    try_set_up_a_new_game,
};
use crate::scenes::{
    read_world_state_of_game, read_world_state_of_game_mut, switch_world_to_scene_of_game_won,
    switch_world_to_scene_of_startup,
};
use crate::test_helper::{calculate_ticks_of_one_cell_of_player, run_frames_with_commands};
use crate::view::CAMERA_ZOOM_AT_THE_START;
use crate::world_constants::{LEVEL_MAX, TILE_SIZE};
use crate::{MenuChoiceKind, QuitChoiceKind, setup_game};

#[must_use]
fn answer_yes_to_quit_question(game: &mut GameInfo<'_>) -> bool {
    const CURRENT_STEPS_PRESSING_ESCAPE: usize = 1;
    run_frames_with_commands(
        game,
        &[InputCommand::QuitRequested],
        CURRENT_STEPS_PRESSING_ESCAPE,
    );

    const CURRENT_STEPS_MARKING_YES: usize = 1;
    run_frames_with_commands(
        game,
        &[InputCommand::KeySelectUp],
        CURRENT_STEPS_MARKING_YES,
    );

    let in_the_game = read_world_state_of_game(game.current_scene.as_ref()).is_some();
    assert!(
        in_the_game,
        "the world is in the game scene while the quit question shows"
    );

    const EXPECTED_PAUSE_WHILE_THE_QUIT_QUESTION_SHOWS: PauseKind = PauseKind::QuitQuestion;
    assert!(
        game.pause == EXPECTED_PAUSE_WHILE_THE_QUIT_QUESTION_SHOWS,
        "the quit question shows after the escape key"
    );

    assert!(
        game.quit_choice == QuitChoiceKind::Yes,
        "yes is the marked button of the quit question after the select up"
    );

    assert!(
        game.pause == EXPECTED_PAUSE_WHILE_THE_QUIT_QUESTION_SHOWS,
        "the world is paused while the quit question shows"
    );

    const CURRENT_STEPS_CHOOSING_YES: usize = 1;
    run_frames_with_commands(game, &[InputCommand::KeyChoose], CURRENT_STEPS_CHOOSING_YES);

    true
}

#[must_use]
fn choose_go_to_menu(game: &mut GameInfo<'_>) -> bool {
    let in_the_game_won = matches!(game.current_scene, Some(SceneKind::GameWon(_)));
    assert!(
        in_the_game_won,
        "the world is in the game won scene before go to menu is chosen"
    );
    assert!(
        game.menu_choice == MenuChoiceKind::StartGame,
        "start game stays marked in the game won scene"
    );

    assert!(
        game.menu_chosen,
        "start game stays chosen in the game won scene"
    );

    const CURRENT_STEPS_CHOOSING_GO_TO_MENU: usize = 1;
    run_frames_with_commands(
        game,
        &[InputCommand::KeyChoose],
        CURRENT_STEPS_CHOOSING_GO_TO_MENU,
    );

    true
}

#[must_use]
fn choose_start_game(game: &mut GameInfo<'_>) -> bool {
    let in_the_startup = matches!(game.current_scene, Some(SceneKind::Startup(_)));
    assert!(
        in_the_startup,
        "the world of the test starts in the startup scene"
    );
    assert!(
        game.menu_choice == MenuChoiceKind::StartGame,
        "start game is marked in the menu at the start of the test"
    );

    assert!(
        !game.menu_chosen,
        "no menu choice is chosen at the start of the test"
    );

    assert!(
        game.enemies_left == 0,
        "no enemy is left before the game starts"
    );

    const CURRENT_START_CHOICES: usize = 1;
    run_frames_with_commands(game, &[InputCommand::KeyChoose], CURRENT_START_CHOICES);

    true
}

#[must_use]
fn walk_onto_door_beside_player(game: &mut GameInfo<'_>) -> bool {
    const CURRENT_STEPS_SWITCHING_THE_SCENE: usize = 1;
    run_frames_with_commands(
        game,
        &[InputCommand::KeyMoveRight],
        calculate_ticks_of_one_cell_of_player() - CURRENT_STEPS_SWITCHING_THE_SCENE,
    );

    let world_state_game_before_the_switch = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game_before_the_switch.is_some(),
        "the world is in the game scene one step before the player reaches the door"
    );
    let Some(world_state_game_before_the_switch) = world_state_game_before_the_switch else {
        return false;
    };

    assert!(
        world_state_game_before_the_switch.level_grid.door.visible,
        "the door beside the player is visible before the switch"
    );

    assert!(
        !is_collider_on_place_in_cell(
            world_state_game_before_the_switch.player.collider,
            world_state_game_before_the_switch.level_grid.door.cell,
            game.settings.player_size,
            TILE_SIZE,
        ),
        "the player does not yet stand on the center of the door one step before the switch"
    );

    assert!(
        game.level == LEVEL_MAX,
        "the level before the switch is the last level"
    );

    const EXPECTED_LEVEL_OUTCOME_BEFORE_THE_SWITCH: LevelOutcomeKind = LevelOutcomeKind::None;
    assert!(
        game.level_outcome == EXPECTED_LEVEL_OUTCOME_BEFORE_THE_SWITCH,
        "the level is not won before the player reaches the door"
    );

    assert!(
        game.level_outcome == EXPECTED_LEVEL_OUTCOME_BEFORE_THE_SWITCH,
        "the game is not lost before the switch"
    );

    run_frames_with_commands(
        game,
        &[InputCommand::KeyMoveRight],
        CURRENT_STEPS_SWITCHING_THE_SCENE,
    );

    true
}

#[test]
fn scene_given_player_stands_next_to_door_of_level_40_when_player_walks_onto_door_then_music_stop_is_requested()
 {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );

    const CURRENT_LEVEL: i32 = LEVEL_MAX;
    game.level = CURRENT_LEVEL;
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
        CURRENT_LEVEL,
        false,
    );
    assert!(level_set_up, "the last level is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or_default();

    const CURRENT_DOOR_CELL: IVec2 =
        IVec2::new(START_CELL_OF_THE_PLAYER.x + 1, START_CELL_OF_THE_PLAYER.y);
    const CURRENT_DOOR_VISIBLE: bool = true;
    world_state_game_at_the_start.level_grid.door =
        Door::new(CURRENT_DOOR_CELL, CURRENT_DOOR_VISIBLE);
    if !walk_onto_door_beside_player(&mut game) {
        return;
    }

    const EXPECTED_MUSIC_REQUEST: MusicRequestKind = MusicRequestKind::Stop;
    assert_eq!(
        game.music_request, EXPECTED_MUSIC_REQUEST,
        "the music request of the frame that switches to the game won scene should be {EXPECTED_MUSIC_REQUEST:?}, it is {:?}",
        game.music_request
    );
}

#[test]
fn scene_given_player_stands_next_to_door_of_level_40_when_player_walks_onto_door_then_world_is_in_game_won_scene()
 {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );

    const CURRENT_LEVEL: i32 = LEVEL_MAX;
    game.level = CURRENT_LEVEL;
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
        CURRENT_LEVEL,
        false,
    );
    assert!(level_set_up, "the last level is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or_default();

    const CURRENT_DOOR_CELL: IVec2 =
        IVec2::new(START_CELL_OF_THE_PLAYER.x + 1, START_CELL_OF_THE_PLAYER.y);
    const CURRENT_DOOR_VISIBLE: bool = true;
    world_state_game_at_the_start.level_grid.door =
        Door::new(CURRENT_DOOR_CELL, CURRENT_DOOR_VISIBLE);
    if !walk_onto_door_beside_player(&mut game) {
        return;
    }

    let in_the_game_won = matches!(game.current_scene, Some(SceneKind::GameWon(_)));

    const EXPECTED_IN_THE_GAME_WON: bool = true;
    assert_eq!(
        in_the_game_won, EXPECTED_IN_THE_GAME_WON,
        "that the world is in the game won scene after the player walked onto the door of the last level should be {EXPECTED_IN_THE_GAME_WON}, it is {in_the_game_won}"
    );
}

#[test]
fn scene_given_startup_scene_when_start_game_is_chosen_then_door_of_new_game_is_hidden() {
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_startup(&mut game.current_scene);
    if !choose_start_game(&mut game) {
        return;
    }

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world is in the game scene after start game is chosen"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const EXPECTED_DOOR_VISIBLE: bool = false;
    assert_eq!(
        world_state_game.level_grid.door.visible, EXPECTED_DOOR_VISIBLE,
        "that the door of the new game is visible at its start should be {EXPECTED_DOOR_VISIBLE}, it is {}",
        world_state_game.level_grid.door.visible
    );
}

#[test]
fn scene_given_player_stands_next_to_door_of_level_40_when_player_walks_onto_door_then_game_is_not_lost()
 {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );

    const CURRENT_LEVEL: i32 = LEVEL_MAX;
    game.level = CURRENT_LEVEL;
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
        CURRENT_LEVEL,
        false,
    );
    assert!(level_set_up, "the last level is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or_default();

    const CURRENT_DOOR_CELL: IVec2 =
        IVec2::new(START_CELL_OF_THE_PLAYER.x + 1, START_CELL_OF_THE_PLAYER.y);
    const CURRENT_DOOR_VISIBLE: bool = true;
    world_state_game_at_the_start.level_grid.door =
        Door::new(CURRENT_DOOR_CELL, CURRENT_DOOR_VISIBLE);
    if !walk_onto_door_beside_player(&mut game) {
        return;
    }

    const EXPECTED_LEVEL_OUTCOME: LevelOutcomeKind = LevelOutcomeKind::None;
    assert_eq!(
        game.level_outcome, EXPECTED_LEVEL_OUTCOME,
        "the level outcome in the game won scene should be {EXPECTED_LEVEL_OUTCOME:?}, it is {:?}",
        game.level_outcome
    );
}

#[test]
fn scene_given_quit_question_is_shown_when_player_chooses_yes_then_game_is_not_paused() {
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
    if !answer_yes_to_quit_question(&mut game) {
        return;
    }

    const EXPECTED_PAUSE: PauseKind = PauseKind::None;
    assert_eq!(
        game.pause, EXPECTED_PAUSE,
        "the pause of the game after the player chose yes should be {EXPECTED_PAUSE:?}, it is {:?}",
        game.pause
    );
}

#[test]
fn scene_given_player_stands_next_to_door_of_level_40_when_player_walks_onto_door_then_world_state_of_game_scene_is_not_held()
 {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );

    const CURRENT_LEVEL: i32 = LEVEL_MAX;
    game.level = CURRENT_LEVEL;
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
        CURRENT_LEVEL,
        false,
    );
    assert!(level_set_up, "the last level is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or_default();

    const CURRENT_DOOR_CELL: IVec2 =
        IVec2::new(START_CELL_OF_THE_PLAYER.x + 1, START_CELL_OF_THE_PLAYER.y);
    const CURRENT_DOOR_VISIBLE: bool = true;
    world_state_game_at_the_start.level_grid.door =
        Door::new(CURRENT_DOOR_CELL, CURRENT_DOOR_VISIBLE);
    if !walk_onto_door_beside_player(&mut game) {
        return;
    }

    let in_the_game = read_world_state_of_game(game.current_scene.as_ref()).is_some();

    const EXPECTED_IN_THE_GAME: bool = false;
    assert_eq!(
        in_the_game, EXPECTED_IN_THE_GAME,
        "that the world state of the game scene is still held after the door of the last level should be {EXPECTED_IN_THE_GAME}, it is {in_the_game}"
    );
}

#[test]
fn scene_given_quit_question_is_shown_when_player_chooses_yes_then_world_state_of_game_scene_is_not_held()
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
    if !answer_yes_to_quit_question(&mut game) {
        return;
    }

    let in_the_game = read_world_state_of_game(game.current_scene.as_ref()).is_some();

    const EXPECTED_IN_THE_GAME: bool = false;
    assert_eq!(
        in_the_game, EXPECTED_IN_THE_GAME,
        "that the world state of the game scene is still held after the player chose yes should be {EXPECTED_IN_THE_GAME}, it is {in_the_game}"
    );
}

#[test]
fn scene_given_startup_scene_when_start_game_is_chosen_then_world_is_in_game_scene() {
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_startup(&mut game.current_scene);
    if !choose_start_game(&mut game) {
        return;
    }

    let in_the_game = read_world_state_of_game(game.current_scene.as_ref()).is_some();

    const EXPECTED_IN_THE_GAME: bool = true;
    assert_eq!(
        in_the_game, EXPECTED_IN_THE_GAME,
        "that the world is in the game scene after start game is chosen should be {EXPECTED_IN_THE_GAME}, it is {in_the_game}"
    );
}

#[test]
fn scene_given_game_won_scene_when_player_chooses_go_to_menu_then_world_state_of_game_won_scene_is_not_held()
 {
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_startup(&mut game.current_scene);

    const CURRENT_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::StartGame;
    game.menu_choice = CURRENT_MENU_CHOICE;

    const CURRENT_MENU_CHOSEN: bool = true;
    game.menu_chosen = CURRENT_MENU_CHOSEN;
    switch_world_to_scene_of_game_won(&mut game.current_scene);
    if !choose_go_to_menu(&mut game) {
        return;
    }

    let in_the_game_won = matches!(game.current_scene, Some(SceneKind::GameWon(_)));

    const EXPECTED_IN_THE_GAME_WON: bool = false;
    assert_eq!(
        in_the_game_won, EXPECTED_IN_THE_GAME_WON,
        "that the world state of the game won scene is still held after go to menu should be {EXPECTED_IN_THE_GAME_WON}, it is {in_the_game_won}"
    );
}

#[test]
fn scene_given_game_won_scene_when_player_chooses_go_to_menu_then_quit_is_not_requested() {
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_startup(&mut game.current_scene);

    const CURRENT_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::StartGame;
    game.menu_choice = CURRENT_MENU_CHOICE;

    const CURRENT_MENU_CHOSEN: bool = true;
    game.menu_chosen = CURRENT_MENU_CHOSEN;
    switch_world_to_scene_of_game_won(&mut game.current_scene);
    if !choose_go_to_menu(&mut game) {
        return;
    }

    const EXPECTED_QUIT_REQUESTED: bool = false;
    assert_eq!(
        game.quit_requested, EXPECTED_QUIT_REQUESTED,
        "that the quit is requested after the player chose go to menu should be {EXPECTED_QUIT_REQUESTED}, it is {}",
        game.quit_requested
    );
}

#[test]
fn scene_given_game_won_scene_when_player_chooses_go_to_menu_then_world_is_in_startup_scene() {
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_startup(&mut game.current_scene);

    const CURRENT_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::StartGame;
    game.menu_choice = CURRENT_MENU_CHOICE;

    const CURRENT_MENU_CHOSEN: bool = true;
    game.menu_chosen = CURRENT_MENU_CHOSEN;
    switch_world_to_scene_of_game_won(&mut game.current_scene);
    if !choose_go_to_menu(&mut game) {
        return;
    }

    let in_the_startup = matches!(game.current_scene, Some(SceneKind::Startup(_)));

    const EXPECTED_IN_THE_STARTUP: bool = true;
    assert_eq!(
        in_the_startup, EXPECTED_IN_THE_STARTUP,
        "that the world is in the startup scene after the player chose go to menu should be {EXPECTED_IN_THE_STARTUP}, it is {in_the_startup}"
    );
}

#[test]
fn scene_given_player_stands_next_to_door_of_level_40_when_player_walks_onto_door_then_level_40_is_not_marked_won()
 {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );

    const CURRENT_LEVEL: i32 = LEVEL_MAX;
    game.level = CURRENT_LEVEL;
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
        CURRENT_LEVEL,
        false,
    );
    assert!(level_set_up, "the last level is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or_default();

    const CURRENT_DOOR_CELL: IVec2 =
        IVec2::new(START_CELL_OF_THE_PLAYER.x + 1, START_CELL_OF_THE_PLAYER.y);
    const CURRENT_DOOR_VISIBLE: bool = true;
    world_state_game_at_the_start.level_grid.door =
        Door::new(CURRENT_DOOR_CELL, CURRENT_DOOR_VISIBLE);
    if !walk_onto_door_beside_player(&mut game) {
        return;
    }

    const EXPECTED_LEVEL_OUTCOME: LevelOutcomeKind = LevelOutcomeKind::None;
    assert_eq!(
        game.level_outcome, EXPECTED_LEVEL_OUTCOME,
        "the level outcome after the door of the last level, which shows the game won scene in place of the win screen, should be {EXPECTED_LEVEL_OUTCOME:?}, it is {:?}",
        game.level_outcome
    );
}

#[test]
fn scene_given_player_stands_next_to_door_of_level_40_when_player_walks_onto_door_then_level_stays_40()
 {
    let game_settings = SETTINGS_AT_START;
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );

    const CURRENT_LEVEL: i32 = LEVEL_MAX;
    game.level = CURRENT_LEVEL;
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
        CURRENT_LEVEL,
        false,
    );
    assert!(level_set_up, "the last level is set up");

    let world_state_game_at_the_start = read_world_state_of_game_mut(game.current_scene.as_mut());
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test starts in the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    world_state_game_at_the_start.level_grid.wall_solid_count = 0;
    world_state_game_at_the_start
        .level_grid
        .wall_destructible_count = 0;
    world_state_game_at_the_start.enemy_count = 0;
    world_state_game_at_the_start.enemies_alive =
        i32::try_from(world_state_game_at_the_start.enemy_count).unwrap_or_default();

    const CURRENT_DOOR_CELL: IVec2 =
        IVec2::new(START_CELL_OF_THE_PLAYER.x + 1, START_CELL_OF_THE_PLAYER.y);
    const CURRENT_DOOR_VISIBLE: bool = true;
    world_state_game_at_the_start.level_grid.door =
        Door::new(CURRENT_DOOR_CELL, CURRENT_DOOR_VISIBLE);
    if !walk_onto_door_beside_player(&mut game) {
        return;
    }

    const EXPECTED_LEVEL: i32 = 40;
    assert_eq!(
        game.level, EXPECTED_LEVEL,
        "the level in the game won scene should be {EXPECTED_LEVEL}, it is {}",
        game.level
    );
}

#[test]
fn scene_given_startup_scene_when_start_game_is_chosen_then_lives_left_are_3() {
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_startup(&mut game.current_scene);
    if !choose_start_game(&mut game) {
        return;
    }

    const EXPECTED_LIVES_LEFT: i32 = 3;
    assert_eq!(
        game.lives_left, EXPECTED_LIVES_LEFT,
        "the lives left of the new game should be {EXPECTED_LIVES_LEFT}, they are {}",
        game.lives_left
    );
}

#[test]
fn scene_given_startup_scene_when_start_game_is_chosen_then_enemies_left_are_1() {
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_startup(&mut game.current_scene);
    if !choose_start_game(&mut game) {
        return;
    }

    const EXPECTED_ENEMIES_LEFT: i32 = 1;
    assert_eq!(
        game.enemies_left, EXPECTED_ENEMIES_LEFT,
        "the enemies left of the new game should be {EXPECTED_ENEMIES_LEFT}, they are {}",
        game.enemies_left
    );
}

#[test]
fn scene_given_startup_scene_when_start_game_is_chosen_then_level_outcome_is_none() {
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_startup(&mut game.current_scene);
    if !choose_start_game(&mut game) {
        return;
    }

    const EXPECTED_LEVEL_OUTCOME: LevelOutcomeKind = LevelOutcomeKind::None;
    assert_eq!(
        game.level_outcome, EXPECTED_LEVEL_OUTCOME,
        "the level outcome of the new game should be {EXPECTED_LEVEL_OUTCOME:?}, it is {:?}",
        game.level_outcome
    );
}

#[test]
fn scene_given_startup_scene_when_start_game_is_chosen_then_game_is_not_paused() {
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_startup(&mut game.current_scene);
    if !choose_start_game(&mut game) {
        return;
    }

    const EXPECTED_PAUSE: PauseKind = PauseKind::None;
    assert_eq!(
        game.pause, EXPECTED_PAUSE,
        "the pause of the new game should be {EXPECTED_PAUSE:?}, it is {:?}",
        game.pause
    );
}

#[test]
fn scene_given_startup_scene_when_start_game_is_chosen_then_level_is_1() {
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_startup(&mut game.current_scene);
    if !choose_start_game(&mut game) {
        return;
    }

    const EXPECTED_LEVEL: i32 = 1;
    assert_eq!(
        game.level, EXPECTED_LEVEL,
        "the level of the new game should be {EXPECTED_LEVEL}, it is {}",
        game.level
    );
}

#[test]
fn scene_given_startup_scene_when_start_game_is_chosen_then_level_is_13_by_9_cells() {
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_startup(&mut game.current_scene);
    if !choose_start_game(&mut game) {
        return;
    }

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world is in the game scene after start game is chosen"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const EXPECTED_LEVEL_SIZE: IVec2 = IVec2::new(13, 9);
    assert_eq!(
        world_state_game.level_grid.level_size, EXPECTED_LEVEL_SIZE,
        "the size of the level of the new game should be {EXPECTED_LEVEL_SIZE}, it is {}",
        world_state_game.level_grid.level_size
    );
}

#[test]
fn scene_given_startup_scene_when_start_game_is_chosen_then_world_holds_1_enemy() {
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_startup(&mut game.current_scene);
    if !choose_start_game(&mut game) {
        return;
    }

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world is in the game scene after start game is chosen"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const EXPECTED_ENEMY_COUNT: usize = 1;
    assert_eq!(
        world_state_game.enemy_count, EXPECTED_ENEMY_COUNT,
        "the enemy count of the new game should be {EXPECTED_ENEMY_COUNT}, it is {}",
        world_state_game.enemy_count
    );
}

#[test]
fn scene_given_startup_scene_when_start_game_is_chosen_then_world_holds_no_bomb() {
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_startup(&mut game.current_scene);
    if !choose_start_game(&mut game) {
        return;
    }

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world is in the game scene after start game is chosen"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const EXPECTED_BOMB_COUNT: usize = 0;
    assert_eq!(
        world_state_game.bomb_count, EXPECTED_BOMB_COUNT,
        "the bomb count of the new game should be {EXPECTED_BOMB_COUNT}, it is {}",
        world_state_game.bomb_count
    );
}

#[test]
fn scene_given_startup_scene_when_start_game_is_chosen_then_no_enemy_stands_inside_a_pillar_or_standing_wall()
 {
    let mut game_settings = SETTINGS_AT_START;
    game_settings.enemies_per_level = i32::try_from(ENEMIES_PER_LEVEL_MAX).unwrap_or_default();
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_startup(&mut game.current_scene);
    if !choose_start_game(&mut game) {
        return;
    }

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world is in the game scene after start game is chosen"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let mut cells = vec![LevelCell::default(); LEVEL_CELL_MAX];
    let count_of_the_cells = calculate_count_cells_grid(world_state_game.level_grid.level_size);
    calculate_blocking_and_walkable_cells_of_level(
        world_state_game.level_grid.level_size,
        world_state_game
            .level_grid
            .walls_solid
            .get(..world_state_game.level_grid.wall_solid_count)
            .unwrap_or(&[]),
        world_state_game
            .level_grid
            .walls_destructible
            .get(..world_state_game.level_grid.wall_destructible_count)
            .unwrap_or(&[]),
        world_state_game
            .bombs
            .get(..world_state_game.bomb_count)
            .unwrap_or(&[]),
        cells.get_mut(..count_of_the_cells).unwrap_or(&mut []),
    );

    let mut enemies_inside_a_wall = 0;
    for collider in world_state_game
        .enemies
        .get(..world_state_game.enemy_count)
        .unwrap_or(&[])
        .iter()
        .map(|enemy| &enemy.collider)
    {
        let index_of_the_cell = get_cell_index(
            calculate_cell_under_collider(*collider, TILE_SIZE),
            world_state_game.level_grid.level_size,
        );
        let on_a_free_cell = index_of_the_cell
            .and_then(|index_of_the_cell| cells.get(index_of_the_cell))
            .is_some_and(|cell| cell.blocking == CellBlockingKind::Free);
        if !on_a_free_cell {
            enemies_inside_a_wall += 1;
        }
    }

    const EXPECTED_ENEMIES_INSIDE_A_WALL: i32 = 0;
    assert_eq!(
        enemies_inside_a_wall, EXPECTED_ENEMIES_INSIDE_A_WALL,
        "the enemies of the new game that stand inside a pillar or a standing wall should be {EXPECTED_ENEMIES_INSIDE_A_WALL}, they are {enemies_inside_a_wall}"
    );
}

#[test]
fn scene_given_startup_scene_when_start_game_is_chosen_then_no_enemy_stands_on_another_enemy() {
    let mut game_settings = SETTINGS_AT_START;
    game_settings.enemies_per_level = i32::try_from(ENEMIES_PER_LEVEL_MAX).unwrap_or_default();
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        game_settings,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_startup(&mut game.current_scene);
    if !choose_start_game(&mut game) {
        return;
    }

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world is in the game scene after start game is chosen"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let enemies = world_state_game
        .enemies
        .get(..world_state_game.enemy_count)
        .unwrap_or(&[]);
    let mut pairs_of_enemies_on_one_another = 0;
    for (index_left, enemy_left) in enemies.iter().enumerate() {
        for (index_right, enemy_right) in enemies.iter().enumerate() {
            if index_left >= index_right {
                continue;
            }

            if check_collision_recs(enemy_left.collider, enemy_right.collider) {
                pairs_of_enemies_on_one_another += 1;
            }
        }
    }

    const EXPECTED_PAIRS_OF_ENEMIES_ON_ONE_ANOTHER: i32 = 0;
    assert_eq!(
        pairs_of_enemies_on_one_another, EXPECTED_PAIRS_OF_ENEMIES_ON_ONE_ANOTHER,
        "the pairs of enemies of the new game that stand on one another should be {EXPECTED_PAIRS_OF_ENEMIES_ON_ONE_ANOTHER}, they are {pairs_of_enemies_on_one_another}"
    );
}

#[test]
fn scene_given_game_won_scene_when_player_chooses_go_to_menu_then_no_menu_choice_is_chosen() {
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_startup(&mut game.current_scene);

    const CURRENT_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::StartGame;
    game.menu_choice = CURRENT_MENU_CHOICE;

    const CURRENT_MENU_CHOSEN: bool = true;
    game.menu_chosen = CURRENT_MENU_CHOSEN;
    switch_world_to_scene_of_game_won(&mut game.current_scene);
    if !choose_go_to_menu(&mut game) {
        return;
    }

    let menu_chosen = game.menu_chosen;

    const EXPECTED_MENU_CHOSEN: bool = false;
    assert_eq!(
        menu_chosen, EXPECTED_MENU_CHOSEN,
        "that the menu choice is chosen after go to menu should be {EXPECTED_MENU_CHOSEN}, it is {menu_chosen}"
    );
}

#[test]
fn scene_given_quit_question_is_shown_when_player_chooses_yes_then_no_menu_choice_is_chosen() {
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
    if !answer_yes_to_quit_question(&mut game) {
        return;
    }

    let menu_chosen = game.menu_chosen;

    const EXPECTED_MENU_CHOSEN: bool = false;
    assert_eq!(
        menu_chosen, EXPECTED_MENU_CHOSEN,
        "that the menu choice is chosen after the player chose yes should be {EXPECTED_MENU_CHOSEN}, it is {menu_chosen}"
    );
}

#[test]
fn scene_given_startup_scene_when_start_game_is_chosen_then_player_has_3_lives() {
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_startup(&mut game.current_scene);
    if !choose_start_game(&mut game) {
        return;
    }

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world is in the game scene after start game is chosen"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const EXPECTED_PLAYER_LIVES: i32 = 3;
    assert_eq!(
        world_state_game.player.lives, EXPECTED_PLAYER_LIVES,
        "the lives of the player of the new game should be {EXPECTED_PLAYER_LIVES}, they are {}",
        world_state_game.player.lives
    );
}

#[test]
fn scene_given_startup_scene_when_start_game_is_chosen_then_player_stands_on_start_cell() {
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_startup(&mut game.current_scene);
    if !choose_start_game(&mut game) {
        return;
    }

    let world_state_game = read_world_state_of_game(game.current_scene.as_ref());
    assert!(
        world_state_game.is_some(),
        "the world is in the game scene after start game is chosen"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const EXPECTED_PLAYER_COLLIDER: IRect = IRect {
        x: 18 * METER / 100,
        y: 18 * METER / 100,
        w: 12 * METER / 100,
        h: 12 * METER / 100,
    };
    assert_eq!(
        world_state_game.player.collider, EXPECTED_PLAYER_COLLIDER,
        "the collider of the player of the new game should be {EXPECTED_PLAYER_COLLIDER:?}, it is {:?}",
        world_state_game.player.collider
    );
}

#[test]
fn scene_given_quit_question_is_shown_when_player_chooses_yes_then_quit_question_closes() {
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
    if !answer_yes_to_quit_question(&mut game) {
        return;
    }

    const EXPECTED_PAUSE: PauseKind = PauseKind::None;
    assert_eq!(
        game.pause, EXPECTED_PAUSE,
        "the pause of the game, which shows the quit question, after the player chose yes should be {EXPECTED_PAUSE:?}, it is {:?}",
        game.pause
    );
}

#[test]
fn scene_given_game_won_scene_when_player_chooses_go_to_menu_then_start_game_is_marked() {
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_startup(&mut game.current_scene);

    const CURRENT_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::StartGame;
    game.menu_choice = CURRENT_MENU_CHOICE;

    const CURRENT_MENU_CHOSEN: bool = true;
    game.menu_chosen = CURRENT_MENU_CHOSEN;
    switch_world_to_scene_of_game_won(&mut game.current_scene);
    if !choose_go_to_menu(&mut game) {
        return;
    }

    let menu_choice = game.menu_choice;

    const EXPECTED_MENU_CHOICE: MenuChoiceKind = MenuChoiceKind::StartGame;
    assert_eq!(
        menu_choice, EXPECTED_MENU_CHOICE,
        "the marked menu choice after go to menu should be {EXPECTED_MENU_CHOICE:?}, it is {menu_choice:?}"
    );
}

#[test]
fn scene_given_startup_scene_when_start_game_is_chosen_then_menu_choice_stays_chosen() {
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_startup(&mut game.current_scene);
    if !choose_start_game(&mut game) {
        return;
    }

    let menu_chosen = game.menu_chosen;

    const EXPECTED_MENU_CHOSEN: bool = true;
    assert_eq!(
        menu_chosen, EXPECTED_MENU_CHOSEN,
        "that the menu choice is chosen after start game is chosen should be {EXPECTED_MENU_CHOSEN}, it is {menu_chosen}"
    );
}

#[test]
fn scene_given_startup_scene_when_start_game_is_chosen_then_world_state_of_startup_scene_is_not_held()
 {
    let mut game = GameInfo::default();
    setup_game(
        &mut game,
        SETTINGS_AT_START,
        Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_AT_THE_START),
    );
    switch_world_to_scene_of_startup(&mut game.current_scene);
    if !choose_start_game(&mut game) {
        return;
    }

    let in_the_startup = matches!(game.current_scene, Some(SceneKind::Startup(_)));

    const EXPECTED_IN_THE_STARTUP: bool = false;
    assert_eq!(
        in_the_startup, EXPECTED_IN_THE_STARTUP,
        "that the world state of the startup scene is still held after start game is chosen should be {EXPECTED_IN_THE_STARTUP}, it is {in_the_startup}"
    );
}

#[test]
fn scene_given_quit_question_is_shown_when_player_chooses_yes_then_quit_is_not_requested() {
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
    if !answer_yes_to_quit_question(&mut game) {
        return;
    }

    const EXPECTED_QUIT_REQUESTED: bool = false;
    assert_eq!(
        game.quit_requested, EXPECTED_QUIT_REQUESTED,
        "that the quit is requested after the player chose yes should be {EXPECTED_QUIT_REQUESTED}, it is {}",
        game.quit_requested
    );
}

#[test]
fn scene_given_quit_question_is_shown_when_player_chooses_yes_then_music_stop_is_requested() {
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
    if !answer_yes_to_quit_question(&mut game) {
        return;
    }

    const EXPECTED_MUSIC_REQUEST: MusicRequestKind = MusicRequestKind::Stop;
    assert_eq!(
        game.music_request, EXPECTED_MUSIC_REQUEST,
        "the music request of the frame in which the player chose yes should be {EXPECTED_MUSIC_REQUEST:?}, it is {:?}",
        game.music_request
    );
}

#[test]
fn scene_given_quit_question_is_shown_when_player_chooses_yes_then_world_is_in_startup_scene() {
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
    if !answer_yes_to_quit_question(&mut game) {
        return;
    }

    let in_the_startup = matches!(game.current_scene, Some(SceneKind::Startup(_)));

    const EXPECTED_IN_THE_STARTUP: bool = true;
    assert_eq!(
        in_the_startup, EXPECTED_IN_THE_STARTUP,
        "that the world is in the startup scene after the player chose yes should be {EXPECTED_IN_THE_STARTUP}, it is {in_the_startup}"
    );
}

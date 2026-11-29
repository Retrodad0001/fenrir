use fenrir_utils::math::{METER, calculate_center_collider, calculate_distance_per_tick};
use fenrir_utils::physics::TICKS_PER_SECOND;
use fenrir_utils::types::{ICircle, IRect};
use glam::IVec2;

use crate::core_entities::{Ball, Paddle};
use crate::core_game_info::GameInfo;
use crate::core_game_info::{GameStatusKind, ScorerKind};
use crate::core_game_settings::{SETTINGS_AT_START, convert_meters_to_world_units as meters};
use crate::core_input::InputCommand;
use crate::core_rendering::describe_render_configuration;
use crate::scene_game::{
    SCENE_GAME_COLLAPSE_TICKS, calculate_position_ball_is_served_at, calculate_radius_of_ball,
    calculate_velocity_of_ball, set_up_a_new_game,
};
use crate::scene_startup::switch_world_to_scene_startup;
use crate::test_helper::{
    EXPECTED_AI_PADDLE_AT_START, EXPECTED_BALL_AT_START, EXPECTED_GOALS_AI_AT_FIRST_LEVEL,
    EXPECTED_GOALS_PLAYER_AT_FIRST_LEVEL, EXPECTED_LEVEL_AT_FIRST_LEVEL,
    EXPECTED_PLAYER_PADDLE_AT_START, EXPECTED_SCORER_AT_FIRST_LEVEL,
    EXPECTED_STATUS_AT_FIRST_LEVEL, EXPECTED_WINS_AT_FIRST_LEVEL, read_scene_state_in_game_scene,
    read_world_state_in_game_scene, run_update_with_commands, run_update_with_frames,
};
use crate::{SOUND_KIND_COUNT, SoundKind, is_sound_to_play, setup_game};

const CURRENT_AI_PADDLE_X: i32 = 18 * METER;
const CURRENT_AI_SPEED_AT_THE_FIRST_LEVEL: i32 = meters(2.5);
const CURRENT_BALL_SPEED: i32 = 5 * METER;
const CURRENT_BALL_START_X: i32 = 9 * METER;
const CURRENT_BALL_START_Y: i32 = 5 * METER;
const CURRENT_BALL_X_BEHIND_THE_AI: i32 = meters(19.62);
const CURRENT_BALL_X_BEHIND_THE_PLAYER: i32 = -METER;
const CURRENT_BALL_Y_ABOVE_THE_AI_PADDLE: i32 = METER;
const CURRENT_BALL_Y_BELOW_THE_AI_PADDLE: i32 = meters(9.48);
const CURRENT_PADDLE_START_Y: i32 = 4 * METER;
const CURRENT_PLAYER_SPEED: i32 = 6 * METER;
const EXPECTED_BALL_VELOCITY_RIGHT_AND_DOWN: IVec2 =
    IVec2::new(5 * METER, meters(2.916_660_156_25));
const EXPECTED_BALL_VELOCITY_RIGHT_AND_UP: IVec2 = IVec2::new(5 * METER, meters(-2.916_660_156_25));
const EXPECTED_PADDLE_SPEED_Y_AFTER_ONE_RAMP_TICK_AT_2_525_METERS_PER_SECOND: i32 =
    meters(0.140_546_875);
const EXPECTED_PADDLE_SPEED_Y_AFTER_ONE_RAMP_TICK_AT_2_5_METERS_PER_SECOND: i32 =
    meters(0.139_160_156_25);
const EXPECTED_PADDLE_SPEED_Y_AFTER_ONE_RAMP_TICK_AT_6_METERS_PER_SECOND: i32 =
    meters(0.333_984_375);
const EXPECTED_RAMP_AFTER_ONE_TICK: i32 = 171;

/// Returns how far a ball with a velocity moves in one tick.
#[must_use]
const fn calculate_ball_step_of_one_tick(velocity: IVec2) -> IVec2 {
    IVec2::new(
        calculate_distance_per_tick(velocity.x),
        calculate_distance_per_tick(velocity.y),
    )
}

/// Returns where a paddle that starts at the start height is after one tick at a speed.
#[must_use]
const fn calculate_paddle_y_after_one_ramp_tick(speed_y: i32) -> i32 {
    CURRENT_PADDLE_START_Y + calculate_distance_per_tick(speed_y)
}

#[test]
fn scene_assert_that_ai_bloom_fades_after_ball_hits_ai_paddle() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_DIRECTION_RIGHT_AND_DOWN: IVec2 = IVec2::new(1, 1);
    let velocity_of_the_ball = calculate_velocity_of_ball(
        SETTINGS_AT_START.ball_speed_meters_per_second,
        CURRENT_DIRECTION_RIGHT_AND_DOWN,
        SETTINGS_AT_START.ball_direction_ratio,
    );
    let radius_of_the_ball = calculate_radius_of_ball(SETTINGS_AT_START.ball_size);
    let distance_per_tick_x_of_the_ball = calculate_distance_per_tick(velocity_of_the_ball.x.abs());
    let gap_of_one_and_a_half_ticks =
        distance_per_tick_x_of_the_ball + distance_per_tick_x_of_the_ball / 2;
    let collider_of_the_ai_paddle = world_state.ai_paddle.collider;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                collider_of_the_ai_paddle.x - gap_of_one_and_a_half_ticks - radius_of_the_ball,
                calculate_center_collider(collider_of_the_ai_paddle).y,
            ),
            radius_of_the_ball,
        ),
        velocity_of_the_ball,
        SETTINGS_AT_START.ball_speed_meters_per_second,
    );

    run_update_with_frames(&mut game, &[&[], &[], &[], &[]]);

    let Some(scene_state) = read_scene_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_BLOOM_TWO_TICKS_AFTER_THE_HIT: i32 = 514;
    assert_eq!(
        scene_state.ai_bloom, EXPECTED_BLOOM_TWO_TICKS_AFTER_THE_HIT,
        "the bloom of the ai paddle two ticks after the ball hit it should be {EXPECTED_BLOOM_TWO_TICKS_AFTER_THE_HIT}, it is {}",
        scene_state.ai_bloom
    );
}

#[test]
fn scene_assert_that_ai_paddle_brakes_when_ball_moves_below_it() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.ai_paddle = Paddle::new(
        IRect::new(
            CURRENT_AI_PADDLE_X,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.ai_speed_at_the_start_meters_per_second,
        0,
    );

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .x,
                CURRENT_BALL_Y_ABOVE_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );
    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state_moving_up) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the frame that moves the ai paddle up",
    ) else {
        return;
    };

    world_state_moving_up.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .x,
                CURRENT_BALL_Y_BELOW_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_VELOCITY: IVec2 = IVec2::new(0, 0);
    assert_eq!(
        world_state.ai_paddle.velocity, EXPECTED_VELOCITY,
        "the velocity of the ai paddle after the brake tick should be {EXPECTED_VELOCITY}, it is {}",
        world_state.ai_paddle.velocity
    );
}

#[test]
fn scene_assert_that_ai_paddle_does_not_bloom_when_ball_hits_player_paddle() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_DIRECTION_LEFT_AND_DOWN: IVec2 = IVec2::new(-1, 1);
    let velocity_of_the_ball = calculate_velocity_of_ball(
        SETTINGS_AT_START.ball_speed_meters_per_second,
        CURRENT_DIRECTION_LEFT_AND_DOWN,
        SETTINGS_AT_START.ball_direction_ratio,
    );
    let radius_of_the_ball = calculate_radius_of_ball(SETTINGS_AT_START.ball_size);
    let distance_per_tick_x_of_the_ball = calculate_distance_per_tick(velocity_of_the_ball.x.abs());
    let gap_of_one_and_a_half_ticks =
        distance_per_tick_x_of_the_ball + distance_per_tick_x_of_the_ball / 2;
    let collider_of_the_player_paddle = world_state.player_paddle.collider;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                collider_of_the_player_paddle.x
                    + collider_of_the_player_paddle.w
                    + gap_of_one_and_a_half_ticks
                    + radius_of_the_ball,
                calculate_center_collider(collider_of_the_player_paddle).y,
            ),
            radius_of_the_ball,
        ),
        velocity_of_the_ball,
        SETTINGS_AT_START.ball_speed_meters_per_second,
    );

    run_update_with_frames(&mut game, &[&[], &[], &[], &[]]);

    let Some(scene_state) = read_scene_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_AI_BLOOM: i32 = 0;
    assert_eq!(
        scene_state.ai_bloom, EXPECTED_AI_BLOOM,
        "the bloom of the ai paddle after the ball hit the player paddle should be {EXPECTED_AI_BLOOM}, it is {}",
        scene_state.ai_bloom
    );
}

#[test]
fn scene_assert_that_ai_paddle_gains_downward_velocity_when_ball_stays_below_it() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.ai_paddle = Paddle::new(
        IRect::new(
            CURRENT_AI_PADDLE_X,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.ai_speed_at_the_start_meters_per_second,
        0,
    );

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .x,
                CURRENT_BALL_Y_ABOVE_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );
    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state_moving_up) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the frame that moves the ai paddle up",
    ) else {
        return;
    };

    world_state_moving_up.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .x,
                CURRENT_BALL_Y_BELOW_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[], &[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_VELOCITY: IVec2 = IVec2::new(
        0,
        EXPECTED_PADDLE_SPEED_Y_AFTER_ONE_RAMP_TICK_AT_2_5_METERS_PER_SECOND,
    );
    assert_eq!(
        world_state.ai_paddle.velocity, EXPECTED_VELOCITY,
        "the velocity of the ai paddle after the ticks should be {EXPECTED_VELOCITY}, it is {}",
        world_state.ai_paddle.velocity
    );
}

#[test]
fn scene_assert_that_ai_paddle_gains_upward_velocity_when_ball_is_above_it() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.ai_paddle = Paddle::new(
        IRect::new(
            CURRENT_AI_PADDLE_X,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.ai_speed_at_the_start_meters_per_second,
        0,
    );

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .x,
                CURRENT_BALL_Y_ABOVE_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_VELOCITY: IVec2 = IVec2::new(
        0,
        -EXPECTED_PADDLE_SPEED_Y_AFTER_ONE_RAMP_TICK_AT_2_5_METERS_PER_SECOND,
    );
    assert_eq!(
        world_state.ai_paddle.velocity, EXPECTED_VELOCITY,
        "the velocity of the ai paddle after the up tick should be {EXPECTED_VELOCITY}, it is {}",
        world_state.ai_paddle.velocity
    );
}

#[test]
fn scene_assert_that_ai_paddle_has_speed_of_second_level_after_level_rises() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    game.wins = SETTINGS_AT_START.wins_per_level - 1;
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.player_paddle.speed = CURRENT_PLAYER_SPEED;
    world_state_at_the_start.ai_paddle.speed = CURRENT_AI_SPEED_AT_THE_FIRST_LEVEL;
    world_state_at_the_start.player_paddle.collider = IRect::new(
        SETTINGS_AT_START.paddle_margin_x,
        CURRENT_PADDLE_START_Y,
        SETTINGS_AT_START.paddle_width,
        SETTINGS_AT_START.paddle_height,
    );
    world_state_at_the_start.ai_paddle.collider = IRect::new(
        CURRENT_AI_PADDLE_X,
        CURRENT_PADDLE_START_Y,
        SETTINGS_AT_START.paddle_width,
        SETTINGS_AT_START.paddle_height,
    );

    const CURRENT_BALL_Y_LEVEL_WITH_THE_AI_PADDLE: i32 = CURRENT_PADDLE_START_Y + METER;
    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_AI,
                CURRENT_BALL_Y_LEVEL_WITH_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[], &[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_AI_SPEED_AT_THE_SECOND_LEVEL: i32 = meters(2.525);
    assert_eq!(
        world_state.ai_paddle.speed, EXPECTED_AI_SPEED_AT_THE_SECOND_LEVEL,
        "the speed of the ai paddle at the second level should be {EXPECTED_AI_SPEED_AT_THE_SECOND_LEVEL}, it is {}",
        world_state.ai_paddle.speed
    );
}

#[test]
fn scene_assert_that_ai_paddle_keeps_its_speed_when_ball_is_above_it() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.ai_paddle = Paddle::new(
        IRect::new(
            CURRENT_AI_PADDLE_X,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.ai_speed_at_the_start_meters_per_second,
        0,
    );

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .x,
                CURRENT_BALL_Y_ABOVE_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_PADDLE_SPEED: i32 = meters(2.5);
    assert_eq!(
        world_state.ai_paddle.speed, EXPECTED_PADDLE_SPEED,
        "the speed of the ai paddle after the up tick should be {EXPECTED_PADDLE_SPEED}, it is {}",
        world_state.ai_paddle.speed
    );
}

#[test]
fn scene_assert_that_ai_paddle_keeps_its_speed_when_ball_moves_below_it() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.ai_paddle = Paddle::new(
        IRect::new(
            CURRENT_AI_PADDLE_X,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.ai_speed_at_the_start_meters_per_second,
        0,
    );

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .x,
                CURRENT_BALL_Y_ABOVE_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );
    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state_moving_up) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the frame that moves the ai paddle up",
    ) else {
        return;
    };

    world_state_moving_up.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .x,
                CURRENT_BALL_Y_BELOW_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_PADDLE_SPEED: i32 = meters(2.5);
    assert_eq!(
        world_state.ai_paddle.speed, EXPECTED_PADDLE_SPEED,
        "the speed of the ai paddle after the brake tick should be {EXPECTED_PADDLE_SPEED}, it is {}",
        world_state.ai_paddle.speed
    );
}

#[test]
fn scene_assert_that_ai_paddle_keeps_its_speed_when_ball_stays_below_it() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.ai_paddle = Paddle::new(
        IRect::new(
            CURRENT_AI_PADDLE_X,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.ai_speed_at_the_start_meters_per_second,
        0,
    );

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .x,
                CURRENT_BALL_Y_ABOVE_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );
    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state_moving_up) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the frame that moves the ai paddle up",
    ) else {
        return;
    };

    world_state_moving_up.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .x,
                CURRENT_BALL_Y_BELOW_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[], &[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_PADDLE_SPEED: i32 = meters(2.5);
    assert_eq!(
        world_state.ai_paddle.speed, EXPECTED_PADDLE_SPEED,
        "the speed of the ai paddle after the ticks should be {EXPECTED_PADDLE_SPEED}, it is {}",
        world_state.ai_paddle.speed
    );
}

#[test]
fn scene_assert_that_ai_paddle_moves_down_toward_served_ball_at_second_level() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    game.wins = SETTINGS_AT_START.wins_per_level - 1;
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.player_paddle.speed = CURRENT_PLAYER_SPEED;
    world_state_at_the_start.ai_paddle.speed = CURRENT_AI_SPEED_AT_THE_FIRST_LEVEL;
    world_state_at_the_start.player_paddle.collider = IRect::new(
        SETTINGS_AT_START.paddle_margin_x,
        CURRENT_PADDLE_START_Y,
        SETTINGS_AT_START.paddle_width,
        SETTINGS_AT_START.paddle_height,
    );
    world_state_at_the_start.ai_paddle.collider = IRect::new(
        CURRENT_AI_PADDLE_X,
        CURRENT_PADDLE_START_Y,
        SETTINGS_AT_START.paddle_width,
        SETTINGS_AT_START.paddle_height,
    );

    const CURRENT_BALL_Y_LEVEL_WITH_THE_AI_PADDLE: i32 = CURRENT_PADDLE_START_Y + METER;
    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_AI,
                CURRENT_BALL_Y_LEVEL_WITH_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[], &[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    let expected_collider = IRect::new(
        CURRENT_AI_PADDLE_X,
        calculate_paddle_y_after_one_ramp_tick(
            EXPECTED_PADDLE_SPEED_Y_AFTER_ONE_RAMP_TICK_AT_2_525_METERS_PER_SECOND,
        ),
        meters(0.32),
        2 * METER,
    );
    assert_eq!(
        world_state.ai_paddle.collider, expected_collider,
        "the collider of the ai paddle at the second level should be {expected_collider:?}, it is {:?}",
        world_state.ai_paddle.collider
    );
}

#[test]
fn scene_assert_that_ai_paddle_moves_down_when_ball_stays_below_it() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.ai_paddle = Paddle::new(
        IRect::new(
            CURRENT_AI_PADDLE_X,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.ai_speed_at_the_start_meters_per_second,
        0,
    );

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .x,
                CURRENT_BALL_Y_ABOVE_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );
    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state_moving_up) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the frame that moves the ai paddle up",
    ) else {
        return;
    };

    world_state_moving_up.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .x,
                CURRENT_BALL_Y_BELOW_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[], &[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_COLLIDER: IRect = IRect {
        x: CURRENT_AI_PADDLE_X,
        y: CURRENT_PADDLE_START_Y,
        w: meters(0.32),
        h: 2 * METER,
    };
    assert_eq!(
        world_state.ai_paddle.collider, EXPECTED_COLLIDER,
        "the collider of the ai paddle after the ticks should be {EXPECTED_COLLIDER:?}, it is {:?}",
        world_state.ai_paddle.collider
    );
}

#[test]
fn scene_assert_that_ai_paddle_moves_faster_at_second_level() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    game.wins = SETTINGS_AT_START.wins_per_level - 1;
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.player_paddle.speed = CURRENT_PLAYER_SPEED;
    world_state_at_the_start.ai_paddle.speed = CURRENT_AI_SPEED_AT_THE_FIRST_LEVEL;
    world_state_at_the_start.player_paddle.collider = IRect::new(
        SETTINGS_AT_START.paddle_margin_x,
        CURRENT_PADDLE_START_Y,
        SETTINGS_AT_START.paddle_width,
        SETTINGS_AT_START.paddle_height,
    );
    world_state_at_the_start.ai_paddle.collider = IRect::new(
        CURRENT_AI_PADDLE_X,
        CURRENT_PADDLE_START_Y,
        SETTINGS_AT_START.paddle_width,
        SETTINGS_AT_START.paddle_height,
    );

    const CURRENT_BALL_Y_LEVEL_WITH_THE_AI_PADDLE: i32 = CURRENT_PADDLE_START_Y + METER;
    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_AI,
                CURRENT_BALL_Y_LEVEL_WITH_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[], &[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_VELOCITY: IVec2 = IVec2::new(
        0,
        EXPECTED_PADDLE_SPEED_Y_AFTER_ONE_RAMP_TICK_AT_2_525_METERS_PER_SECOND,
    );
    assert_eq!(
        world_state.ai_paddle.velocity, EXPECTED_VELOCITY,
        "the velocity of the ai paddle at the second level should be {EXPECTED_VELOCITY}, it is {}",
        world_state.ai_paddle.velocity
    );
}

#[test]
fn scene_assert_that_ai_paddle_moves_up_when_ball_is_above_it() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.ai_paddle = Paddle::new(
        IRect::new(
            CURRENT_AI_PADDLE_X,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.ai_speed_at_the_start_meters_per_second,
        0,
    );

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .x,
                CURRENT_BALL_Y_ABOVE_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    let expected_collider = IRect::new(
        CURRENT_AI_PADDLE_X,
        calculate_paddle_y_after_one_ramp_tick(
            -EXPECTED_PADDLE_SPEED_Y_AFTER_ONE_RAMP_TICK_AT_2_5_METERS_PER_SECOND,
        ),
        meters(0.32),
        2 * METER,
    );
    assert_eq!(
        world_state.ai_paddle.collider, expected_collider,
        "the collider of the ai paddle after the up tick should be {expected_collider:?}, it is {:?}",
        world_state.ai_paddle.collider
    );
}

#[test]
fn scene_assert_that_ai_paddle_never_moves_faster_than_its_maximum_speed() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);

    const CURRENT_LEVEL_FAR_ABOVE_THE_MAXIMUM_SPEED: i32 = 999;
    game.level = CURRENT_LEVEL_FAR_ABOVE_THE_MAXIMUM_SPEED;
    game.wins = SETTINGS_AT_START.wins_per_level - 1;
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.player_paddle.speed = CURRENT_PLAYER_SPEED;
    world_state_at_the_start.ai_paddle.speed = CURRENT_AI_SPEED_AT_THE_FIRST_LEVEL;
    world_state_at_the_start.player_paddle.collider = IRect::new(
        SETTINGS_AT_START.paddle_margin_x,
        CURRENT_PADDLE_START_Y,
        SETTINGS_AT_START.paddle_width,
        SETTINGS_AT_START.paddle_height,
    );
    world_state_at_the_start.ai_paddle.collider = IRect::new(
        CURRENT_AI_PADDLE_X,
        CURRENT_PADDLE_START_Y,
        SETTINGS_AT_START.paddle_width,
        SETTINGS_AT_START.paddle_height,
    );

    const CURRENT_BALL_Y_LEVEL_WITH_THE_AI_PADDLE: i32 = CURRENT_PADDLE_START_Y + METER;
    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_AI,
                CURRENT_BALL_Y_LEVEL_WITH_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_AI_SPEED_AT_THE_MAXIMUM: i32 = 7 * METER;
    assert_eq!(
        world_state.ai_paddle.speed, EXPECTED_AI_SPEED_AT_THE_MAXIMUM,
        "the speed of the ai paddle far above the level of the maximum speed should be {EXPECTED_AI_SPEED_AT_THE_MAXIMUM}, it is {}",
        world_state.ai_paddle.speed
    );
}

#[test]
fn scene_assert_that_ai_paddle_ramp_falls_to_0_when_ball_moves_below_it() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.ai_paddle = Paddle::new(
        IRect::new(
            CURRENT_AI_PADDLE_X,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.ai_speed_at_the_start_meters_per_second,
        0,
    );

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .x,
                CURRENT_BALL_Y_ABOVE_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );
    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state_moving_up) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the frame that moves the ai paddle up",
    ) else {
        return;
    };

    world_state_moving_up.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .x,
                CURRENT_BALL_Y_BELOW_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_RAMP_PROGRESS: i32 = 0;
    assert_eq!(
        world_state.ai_paddle.ramp_progress, EXPECTED_RAMP_PROGRESS,
        "the ramp progress of the ai paddle after the brake tick should be {EXPECTED_RAMP_PROGRESS}, it is {}",
        world_state.ai_paddle.ramp_progress
    );
}

#[test]
fn scene_assert_that_ai_paddle_ramps_up_at_second_level() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    game.wins = SETTINGS_AT_START.wins_per_level - 1;
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.player_paddle.speed = CURRENT_PLAYER_SPEED;
    world_state_at_the_start.ai_paddle.speed = CURRENT_AI_SPEED_AT_THE_FIRST_LEVEL;
    world_state_at_the_start.player_paddle.collider = IRect::new(
        SETTINGS_AT_START.paddle_margin_x,
        CURRENT_PADDLE_START_Y,
        SETTINGS_AT_START.paddle_width,
        SETTINGS_AT_START.paddle_height,
    );
    world_state_at_the_start.ai_paddle.collider = IRect::new(
        CURRENT_AI_PADDLE_X,
        CURRENT_PADDLE_START_Y,
        SETTINGS_AT_START.paddle_width,
        SETTINGS_AT_START.paddle_height,
    );

    const CURRENT_BALL_Y_LEVEL_WITH_THE_AI_PADDLE: i32 = CURRENT_PADDLE_START_Y + METER;
    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_AI,
                CURRENT_BALL_Y_LEVEL_WITH_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[], &[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    assert_eq!(
        world_state.ai_paddle.ramp_progress, EXPECTED_RAMP_AFTER_ONE_TICK,
        "the ramp progress of the ai paddle at the second level should be {EXPECTED_RAMP_AFTER_ONE_TICK}, it is {}",
        world_state.ai_paddle.ramp_progress
    );
}

#[test]
fn scene_assert_that_ai_paddle_ramps_up_when_ball_is_above_it() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.ai_paddle = Paddle::new(
        IRect::new(
            CURRENT_AI_PADDLE_X,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.ai_speed_at_the_start_meters_per_second,
        0,
    );

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .x,
                CURRENT_BALL_Y_ABOVE_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    assert_eq!(
        world_state.ai_paddle.ramp_progress, EXPECTED_RAMP_AFTER_ONE_TICK,
        "the ramp progress of the ai paddle after the up tick should be {EXPECTED_RAMP_AFTER_ONE_TICK}, it is {}",
        world_state.ai_paddle.ramp_progress
    );
}

#[test]
fn scene_assert_that_ai_paddle_ramps_up_when_ball_stays_below_it() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.ai_paddle = Paddle::new(
        IRect::new(
            CURRENT_AI_PADDLE_X,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.ai_speed_at_the_start_meters_per_second,
        0,
    );

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .x,
                CURRENT_BALL_Y_ABOVE_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );
    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state_moving_up) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the frame that moves the ai paddle up",
    ) else {
        return;
    };

    world_state_moving_up.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .x,
                CURRENT_BALL_Y_BELOW_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[], &[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    assert_eq!(
        world_state.ai_paddle.ramp_progress, EXPECTED_RAMP_AFTER_ONE_TICK,
        "the ramp progress of the ai paddle after the ticks should be {EXPECTED_RAMP_AFTER_ONE_TICK}, it is {}",
        world_state.ai_paddle.ramp_progress
    );
}

#[test]
fn scene_assert_that_ai_paddle_stands_still_while_game_is_lost() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_of_the_lost_game) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    game.level = SETTINGS_AT_START.lowest_level - 1;
    game.status = GameStatusKind::Lost;

    let ai_paddle_of_the_lost_game = world_state_of_the_lost_game.ai_paddle;

    const CURRENT_STEPS_OF_THE_LOST_GAME: u32 = 5;
    run_update_with_commands(&mut game, &[], CURRENT_STEPS_OF_THE_LOST_GAME);

    let Some(world_state_at_the_end) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    assert_eq!(
        world_state_at_the_end.ai_paddle, ai_paddle_of_the_lost_game,
        "the ai paddle of the unpaused lost game should stay {ai_paddle_of_the_lost_game:?}, it is {:?}",
        world_state_at_the_end.ai_paddle
    );
}

#[test]
fn scene_assert_that_ai_paddle_stays_where_it_brakes_when_ball_moves_below_it() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.ai_paddle = Paddle::new(
        IRect::new(
            CURRENT_AI_PADDLE_X,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.ai_speed_at_the_start_meters_per_second,
        0,
    );

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .x,
                CURRENT_BALL_Y_ABOVE_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );
    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state_moving_up) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the frame that moves the ai paddle up",
    ) else {
        return;
    };

    world_state_moving_up.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .x,
                CURRENT_BALL_Y_BELOW_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    let expected_collider = IRect::new(
        CURRENT_AI_PADDLE_X,
        calculate_paddle_y_after_one_ramp_tick(
            -EXPECTED_PADDLE_SPEED_Y_AFTER_ONE_RAMP_TICK_AT_2_5_METERS_PER_SECOND,
        ),
        meters(0.32),
        2 * METER,
    );
    assert_eq!(
        world_state.ai_paddle.collider, expected_collider,
        "the collider of the ai paddle after the brake tick should be {expected_collider:?}, it is {:?}",
        world_state.ai_paddle.collider
    );
}

#[test]
fn scene_assert_that_ai_paddle_stops_at_bottom_of_field() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.ai_paddle = Paddle::new(
        IRect::new(
            CURRENT_AI_PADDLE_X,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.ai_speed_at_the_start_meters_per_second,
        0,
    );

    const CURRENT_BALL_Y_AT_THE_BOTTOM_OF_THE_FIELD: i32 = meters(10.64);
    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .x,
                CURRENT_BALL_Y_AT_THE_BOTTOM_OF_THE_FIELD,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    const CURRENT_TICKS_OF_FOLLOWING_THE_BALL: u32 = 5 * TICKS_PER_SECOND.unsigned_abs();
    run_update_with_commands(&mut game, &[], CURRENT_TICKS_OF_FOLLOWING_THE_BALL);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_COLLIDER: IRect = IRect {
        x: CURRENT_AI_PADDLE_X,
        y: meters(8.8),
        w: meters(0.32),
        h: 2 * METER,
    };
    assert_eq!(
        world_state.ai_paddle.collider, EXPECTED_COLLIDER,
        "the collider of the ai paddle that follows the ball to the bottom of the field should be {EXPECTED_COLLIDER:?}, it is {:?}",
        world_state.ai_paddle.collider
    );
}

#[test]
fn scene_assert_that_ai_paddle_stops_at_top_of_field() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.ai_paddle = Paddle::new(
        IRect::new(
            CURRENT_AI_PADDLE_X,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.ai_speed_at_the_start_meters_per_second,
        0,
    );

    const CURRENT_BALL_Y_AT_THE_TOP_OF_THE_FIELD: i32 = meters(0.16);
    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .x,
                CURRENT_BALL_Y_AT_THE_TOP_OF_THE_FIELD,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    const CURRENT_TICKS_OF_FOLLOWING_THE_BALL: u32 = 5 * TICKS_PER_SECOND.unsigned_abs();
    run_update_with_commands(&mut game, &[], CURRENT_TICKS_OF_FOLLOWING_THE_BALL);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_COLLIDER: IRect = IRect {
        x: CURRENT_AI_PADDLE_X,
        y: 0,
        w: meters(0.32),
        h: 2 * METER,
    };
    assert_eq!(
        world_state.ai_paddle.collider, EXPECTED_COLLIDER,
        "the collider of the ai paddle that follows the ball to the top of the field should be {EXPECTED_COLLIDER:?}, it is {:?}",
        world_state.ai_paddle.collider
    );
}

#[test]
fn scene_assert_that_ball_bounces_off_ai_paddle_to_the_left() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state.player_paddle.speed = CURRENT_PLAYER_SPEED;
    world_state.ai_paddle.speed = CURRENT_AI_SPEED_AT_THE_FIRST_LEVEL;

    let radius_of_the_ball = calculate_radius_of_ball(SETTINGS_AT_START.ball_size);
    let collider_of_the_ai_paddle = world_state.ai_paddle.collider;

    const CURRENT_DIRECTION_RIGHT_AND_DOWN: IVec2 = IVec2::new(1, 1);
    const CURRENT_GAP_TO_THE_AI_PADDLE: i32 = meters(0.03);
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                collider_of_the_ai_paddle.x - radius_of_the_ball - CURRENT_GAP_TO_THE_AI_PADDLE,
                calculate_center_collider(collider_of_the_ai_paddle).y,
            ),
            radius_of_the_ball,
        ),
        calculate_velocity_of_ball(
            SETTINGS_AT_START.ball_speed_meters_per_second,
            CURRENT_DIRECTION_RIGHT_AND_DOWN,
            SETTINGS_AT_START.ball_direction_ratio,
        ),
        SETTINGS_AT_START.ball_speed_meters_per_second,
    );

    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state_at_the_end) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_VELOCITY_X_OF_THE_BALL: i32 = -5 * METER;
    assert_eq!(
        world_state_at_the_end.ball.velocity.x, EXPECTED_VELOCITY_X_OF_THE_BALL,
        "the horizontal velocity of the ball after it hits the ai paddle should be {EXPECTED_VELOCITY_X_OF_THE_BALL} to the left, it is {}",
        world_state_at_the_end.ball.velocity.x
    );
}

#[test]
fn scene_assert_that_ball_bounces_off_lower_collider_in_correct_direction() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_BALL_Y_NEAR_THE_WALL_BELOW: i32 = meters(10.6);
    const CURRENT_DIRECTION_DOWN: i32 = 1;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(CURRENT_BALL_START_X, CURRENT_BALL_Y_NEAR_THE_WALL_BELOW),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        calculate_velocity_of_ball(
            SETTINGS_AT_START.ball_speed_meters_per_second,
            IVec2::new(1, CURRENT_DIRECTION_DOWN),
            SETTINGS_AT_START.ball_direction_ratio,
        ),
        SETTINGS_AT_START.ball_speed_meters_per_second,
    );

    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    assert_eq!(
        world_state.ball.velocity, EXPECTED_BALL_VELOCITY_RIGHT_AND_UP,
        "the velocity of the ball after it bounced off the lower collider should be {EXPECTED_BALL_VELOCITY_RIGHT_AND_UP}, it is {}",
        world_state.ball.velocity
    );
}

#[test]
fn scene_assert_that_ball_bounces_off_player_paddle_to_the_right() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state.player_paddle.speed = CURRENT_PLAYER_SPEED;
    world_state.ai_paddle.speed = CURRENT_AI_SPEED_AT_THE_FIRST_LEVEL;

    let radius_of_the_ball = calculate_radius_of_ball(SETTINGS_AT_START.ball_size);
    let collider_of_the_player_paddle = world_state.player_paddle.collider;

    const CURRENT_DIRECTION_LEFT_AND_DOWN: IVec2 = IVec2::new(-1, 1);
    const CURRENT_GAP_TO_THE_PLAYER_PADDLE: i32 = meters(0.03);
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                collider_of_the_player_paddle.x
                    + collider_of_the_player_paddle.w
                    + radius_of_the_ball
                    + CURRENT_GAP_TO_THE_PLAYER_PADDLE,
                calculate_center_collider(collider_of_the_player_paddle).y,
            ),
            radius_of_the_ball,
        ),
        calculate_velocity_of_ball(
            SETTINGS_AT_START.ball_speed_meters_per_second,
            CURRENT_DIRECTION_LEFT_AND_DOWN,
            SETTINGS_AT_START.ball_direction_ratio,
        ),
        SETTINGS_AT_START.ball_speed_meters_per_second,
    );

    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state_at_the_end) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_VELOCITY_X_OF_THE_BALL: i32 = 5 * METER;
    assert_eq!(
        world_state_at_the_end.ball.velocity.x, EXPECTED_VELOCITY_X_OF_THE_BALL,
        "the horizontal velocity of the ball after it hits the player paddle should be {EXPECTED_VELOCITY_X_OF_THE_BALL} to the right, it is {}",
        world_state_at_the_end.ball.velocity.x
    );
}

#[test]
fn scene_assert_that_ball_bounces_off_upper_collider_in_correct_direction() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_BALL_Y_NEAR_THE_WALL_ABOVE: i32 = meters(0.2);
    const CURRENT_DIRECTION_UP: i32 = -1;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(CURRENT_BALL_START_X, CURRENT_BALL_Y_NEAR_THE_WALL_ABOVE),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        calculate_velocity_of_ball(
            SETTINGS_AT_START.ball_speed_meters_per_second,
            IVec2::new(1, CURRENT_DIRECTION_UP),
            SETTINGS_AT_START.ball_direction_ratio,
        ),
        SETTINGS_AT_START.ball_speed_meters_per_second,
    );

    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    assert_eq!(
        world_state.ball.velocity, EXPECTED_BALL_VELOCITY_RIGHT_AND_DOWN,
        "the velocity of the ball after it bounced off the upper collider should be {EXPECTED_BALL_VELOCITY_RIGHT_AND_DOWN}, it is {}",
        world_state.ball.velocity
    );
}

#[test]
fn scene_assert_that_ball_hitting_ai_paddle_starts_no_shake() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_DIRECTION_RIGHT_AND_DOWN: IVec2 = IVec2::new(1, 1);
    let velocity_of_the_ball = calculate_velocity_of_ball(
        SETTINGS_AT_START.ball_speed_meters_per_second,
        CURRENT_DIRECTION_RIGHT_AND_DOWN,
        SETTINGS_AT_START.ball_direction_ratio,
    );
    let radius_of_the_ball = calculate_radius_of_ball(SETTINGS_AT_START.ball_size);
    let distance_per_tick_x_of_the_ball = calculate_distance_per_tick(velocity_of_the_ball.x.abs());
    let gap_of_one_and_a_half_ticks =
        distance_per_tick_x_of_the_ball + distance_per_tick_x_of_the_ball / 2;
    let collider_of_the_ai_paddle = world_state.ai_paddle.collider;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                collider_of_the_ai_paddle.x - gap_of_one_and_a_half_ticks - radius_of_the_ball,
                calculate_center_collider(collider_of_the_ai_paddle).y,
            ),
            radius_of_the_ball,
        ),
        velocity_of_the_ball,
        SETTINGS_AT_START.ball_speed_meters_per_second,
    );

    run_update_with_frames(&mut game, &[&[], &[], &[], &[]]);

    let Some(scene_state) = read_scene_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_SHAKE: i32 = 0;
    assert_eq!(
        scene_state.shake, EXPECTED_SHAKE,
        "the shake after the ball hit the ai paddle should be {EXPECTED_SHAKE}, it is {}",
        scene_state.shake
    );
}

#[test]
fn scene_assert_that_ball_is_served_from_center_after_goal() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state.player_paddle.speed = CURRENT_PLAYER_SPEED;
    world_state.ai_paddle.speed = CURRENT_AI_SPEED_AT_THE_FIRST_LEVEL;
    world_state.ball.current_speed = CURRENT_BALL_SPEED;

    const CURRENT_BALL_Y: i32 = 3 * METER;
    world_state.ball.collider.center = IVec2::new(CURRENT_BALL_X_BEHIND_THE_AI, CURRENT_BALL_Y);

    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state_at_the_end) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_CENTER_OF_THE_BALL: IVec2 = IVec2::new(meters(9.6), meters(5.4));
    assert_eq!(
        world_state_at_the_end.ball.collider.center, EXPECTED_CENTER_OF_THE_BALL,
        "the center of the ball after a goal should be the center of the field {EXPECTED_CENTER_OF_THE_BALL}, it is {}",
        world_state_at_the_end.ball.collider.center
    );
}

#[test]
fn scene_assert_that_ball_keeps_its_speed_when_it_bounces_off_lower_collider() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_BALL_Y_NEAR_THE_WALL_BELOW: i32 = meters(10.6);
    const CURRENT_DIRECTION_DOWN: i32 = 1;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(CURRENT_BALL_START_X, CURRENT_BALL_Y_NEAR_THE_WALL_BELOW),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        calculate_velocity_of_ball(
            SETTINGS_AT_START.ball_speed_meters_per_second,
            IVec2::new(1, CURRENT_DIRECTION_DOWN),
            SETTINGS_AT_START.ball_direction_ratio,
        ),
        SETTINGS_AT_START.ball_speed_meters_per_second,
    );

    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_BALL_SPEED: i32 = 5 * METER;
    assert_eq!(
        world_state.ball.current_speed, EXPECTED_BALL_SPEED,
        "the speed of the ball after it bounced off the lower collider should be {EXPECTED_BALL_SPEED}, it is {}",
        world_state.ball.current_speed
    );
}

#[test]
fn scene_assert_that_ball_keeps_its_speed_when_it_bounces_off_upper_collider() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_BALL_Y_NEAR_THE_WALL_ABOVE: i32 = meters(0.2);
    const CURRENT_DIRECTION_UP: i32 = -1;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(CURRENT_BALL_START_X, CURRENT_BALL_Y_NEAR_THE_WALL_ABOVE),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        calculate_velocity_of_ball(
            SETTINGS_AT_START.ball_speed_meters_per_second,
            IVec2::new(1, CURRENT_DIRECTION_UP),
            SETTINGS_AT_START.ball_direction_ratio,
        ),
        SETTINGS_AT_START.ball_speed_meters_per_second,
    );

    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_BALL_SPEED: i32 = 5 * METER;
    assert_eq!(
        world_state.ball.current_speed, EXPECTED_BALL_SPEED,
        "the speed of the ball after it bounced off the upper collider should be {EXPECTED_BALL_SPEED}, it is {}",
        world_state.ball.current_speed
    );
}

#[test]
fn scene_assert_that_ball_reaches_lower_collider_in_tick_it_bounces_off_it() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_BALL_Y_NEAR_THE_WALL_BELOW: i32 = meters(10.6);
    const CURRENT_DIRECTION_DOWN: i32 = 1;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(CURRENT_BALL_START_X, CURRENT_BALL_Y_NEAR_THE_WALL_BELOW),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        calculate_velocity_of_ball(
            SETTINGS_AT_START.ball_speed_meters_per_second,
            IVec2::new(1, CURRENT_DIRECTION_DOWN),
            SETTINGS_AT_START.ball_direction_ratio,
        ),
        SETTINGS_AT_START.ball_speed_meters_per_second,
    );

    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    let expected_ball_collider = ICircle::new(
        IVec2::new(CURRENT_BALL_START_X, CURRENT_BALL_Y_NEAR_THE_WALL_BELOW)
            + calculate_ball_step_of_one_tick(EXPECTED_BALL_VELOCITY_RIGHT_AND_DOWN),
        meters(0.16),
    );
    assert_eq!(
        world_state.ball.collider, expected_ball_collider,
        "the collider of the ball in the tick it bounced off the lower collider should be {expected_ball_collider:?}, it is {:?}",
        world_state.ball.collider
    );
}

#[test]
fn scene_assert_that_ball_reaches_upper_collider_in_tick_it_bounces_off_it() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_BALL_Y_NEAR_THE_WALL_ABOVE: i32 = meters(0.2);
    const CURRENT_DIRECTION_UP: i32 = -1;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(CURRENT_BALL_START_X, CURRENT_BALL_Y_NEAR_THE_WALL_ABOVE),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        calculate_velocity_of_ball(
            SETTINGS_AT_START.ball_speed_meters_per_second,
            IVec2::new(1, CURRENT_DIRECTION_UP),
            SETTINGS_AT_START.ball_direction_ratio,
        ),
        SETTINGS_AT_START.ball_speed_meters_per_second,
    );

    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    let expected_ball_collider = ICircle::new(
        IVec2::new(CURRENT_BALL_START_X, CURRENT_BALL_Y_NEAR_THE_WALL_ABOVE)
            + calculate_ball_step_of_one_tick(EXPECTED_BALL_VELOCITY_RIGHT_AND_UP),
        meters(0.16),
    );
    assert_eq!(
        world_state.ball.collider, expected_ball_collider,
        "the collider of the ball in the tick it bounced off the upper collider should be {expected_ball_collider:?}, it is {:?}",
        world_state.ball.collider
    );
}

#[test]
fn scene_assert_that_ball_stands_still_while_game_is_lost() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_of_the_lost_game) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    game.level = SETTINGS_AT_START.lowest_level - 1;
    game.status = GameStatusKind::Lost;

    let ball_of_the_lost_game = world_state_of_the_lost_game.ball;

    const CURRENT_STEPS_OF_THE_LOST_GAME: u32 = 5;
    run_update_with_commands(&mut game, &[], CURRENT_STEPS_OF_THE_LOST_GAME);

    let Some(world_state_at_the_end) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    assert_eq!(
        world_state_at_the_end.ball, ball_of_the_lost_game,
        "the ball of the unpaused lost game should stay {ball_of_the_lost_game:?}, it is {:?}",
        world_state_at_the_end.ball
    );
}

#[test]
fn scene_assert_that_choosing_quit_game_after_lost_game_requests_quit() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    if read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    )
    .is_none()
    {
        return;
    }

    game.level = SETTINGS_AT_START.lowest_level - 1;
    game.status = GameStatusKind::Lost;

    run_update_with_frames(
        &mut game,
        &[&[InputCommand::KeySelectDown], &[InputCommand::KeyChoose]],
    );

    const EXPECTED_QUIT_REQUESTED: bool = true;
    assert_eq!(
        game.quit_requested, EXPECTED_QUIT_REQUESTED,
        "that quit is requested after quit game is chosen in the menu of the lost game should be {EXPECTED_QUIT_REQUESTED}, it is {}",
        game.quit_requested
    );
}

#[test]
fn scene_assert_that_choosing_start_game_after_lost_game_places_ai_paddle_at_start() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    if read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    )
    .is_none()
    {
        return;
    }

    const CURRENT_WINS_OF_THE_LOST_GAME: i32 = 2;
    game.wins = CURRENT_WINS_OF_THE_LOST_GAME;

    const CURRENT_GOALS_OF_THE_AI: i32 = 3;
    game.goals_ai = CURRENT_GOALS_OF_THE_AI;
    game.level = SETTINGS_AT_START.lowest_level - 1;
    game.status = GameStatusKind::Lost;

    run_update_with_frames(&mut game, &[&[InputCommand::KeyChoose]]);
    run_update_with_commands(&mut game, &[], SCENE_GAME_COLLAPSE_TICKS.unsigned_abs());

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the game scene starts again after the collapse ends",
    ) else {
        return;
    };

    assert_eq!(
        world_state.ai_paddle, EXPECTED_AI_PADDLE_AT_START,
        "the ai paddle of the restarted game should be {EXPECTED_AI_PADDLE_AT_START:?}, it is {:?}",
        world_state.ai_paddle
    );
}

#[test]
fn scene_assert_that_choosing_start_game_after_lost_game_places_player_paddle_at_start() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    if read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    )
    .is_none()
    {
        return;
    }

    const CURRENT_WINS_OF_THE_LOST_GAME: i32 = 2;
    game.wins = CURRENT_WINS_OF_THE_LOST_GAME;

    const CURRENT_GOALS_OF_THE_AI: i32 = 3;
    game.goals_ai = CURRENT_GOALS_OF_THE_AI;
    game.level = SETTINGS_AT_START.lowest_level - 1;
    game.status = GameStatusKind::Lost;

    run_update_with_frames(&mut game, &[&[InputCommand::KeyChoose]]);
    run_update_with_commands(&mut game, &[], SCENE_GAME_COLLAPSE_TICKS.unsigned_abs());

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the game scene starts again after the collapse ends",
    ) else {
        return;
    };

    assert_eq!(
        world_state.player_paddle, EXPECTED_PLAYER_PADDLE_AT_START,
        "the player paddle of the restarted game should be {EXPECTED_PLAYER_PADDLE_AT_START:?}, it is {:?}",
        world_state.player_paddle
    );
}

#[test]
fn scene_assert_that_choosing_start_game_after_lost_game_restarts_progress_at_first_level() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    if read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    )
    .is_none()
    {
        return;
    }

    const CURRENT_WINS_OF_THE_LOST_GAME: i32 = 2;
    game.wins = CURRENT_WINS_OF_THE_LOST_GAME;

    const CURRENT_GOALS_OF_THE_AI: i32 = 3;
    game.goals_ai = CURRENT_GOALS_OF_THE_AI;
    game.level = SETTINGS_AT_START.lowest_level - 1;
    game.status = GameStatusKind::Lost;

    run_update_with_frames(&mut game, &[&[InputCommand::KeyChoose]]);
    run_update_with_commands(&mut game, &[], SCENE_GAME_COLLAPSE_TICKS.unsigned_abs());

    if read_world_state_in_game_scene(
        &mut game.current_scene,
        "the game scene starts again after the collapse ends",
    )
    .is_none()
    {
        return;
    }

    assert_eq!(
        game.status, EXPECTED_STATUS_AT_FIRST_LEVEL,
        "the status of the restarted game should be {EXPECTED_STATUS_AT_FIRST_LEVEL:?}, it is {:?}",
        game.status
    );
    assert_eq!(
        game.goals_ai, EXPECTED_GOALS_AI_AT_FIRST_LEVEL,
        "the goals of the ai of the restarted game should be {EXPECTED_GOALS_AI_AT_FIRST_LEVEL}, they are {}",
        game.goals_ai
    );
    assert_eq!(
        game.goals_player, EXPECTED_GOALS_PLAYER_AT_FIRST_LEVEL,
        "the goals of the player of the restarted game should be {EXPECTED_GOALS_PLAYER_AT_FIRST_LEVEL}, they are {}",
        game.goals_player
    );
    assert_eq!(
        game.scorer, EXPECTED_SCORER_AT_FIRST_LEVEL,
        "the scorer of the restarted game should be {EXPECTED_SCORER_AT_FIRST_LEVEL:?}, it is {:?}",
        game.scorer
    );
    assert_eq!(
        game.level, EXPECTED_LEVEL_AT_FIRST_LEVEL,
        "the level of the restarted game should be {EXPECTED_LEVEL_AT_FIRST_LEVEL}, it is {}",
        game.level
    );
    assert_eq!(
        game.wins, EXPECTED_WINS_AT_FIRST_LEVEL,
        "the wins of the restarted game should be {EXPECTED_WINS_AT_FIRST_LEVEL}, they are {}",
        game.wins
    );
}

#[test]
fn scene_assert_that_choosing_start_game_after_lost_game_serves_ball_from_center() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    if read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    )
    .is_none()
    {
        return;
    }

    const CURRENT_WINS_OF_THE_LOST_GAME: i32 = 2;
    game.wins = CURRENT_WINS_OF_THE_LOST_GAME;

    const CURRENT_GOALS_OF_THE_AI: i32 = 3;
    game.goals_ai = CURRENT_GOALS_OF_THE_AI;
    game.level = SETTINGS_AT_START.lowest_level - 1;
    game.status = GameStatusKind::Lost;

    run_update_with_frames(&mut game, &[&[InputCommand::KeyChoose]]);
    run_update_with_commands(&mut game, &[], SCENE_GAME_COLLAPSE_TICKS.unsigned_abs());

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the game scene starts again after the collapse ends",
    ) else {
        return;
    };

    assert_eq!(
        world_state.ball, EXPECTED_BALL_AT_START,
        "the ball of the restarted game should be {EXPECTED_BALL_AT_START:?}, it is {:?}",
        world_state.ball
    );
}

#[test]
fn scene_assert_that_escape_in_game_scene_requests_quit() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_DIRECTION_RIGHT_AND_DOWN: IVec2 = IVec2::new(1, 1);
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(CURRENT_BALL_START_X, CURRENT_BALL_START_Y),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        calculate_velocity_of_ball(
            SETTINGS_AT_START.ball_speed_meters_per_second,
            CURRENT_DIRECTION_RIGHT_AND_DOWN,
            SETTINGS_AT_START.ball_direction_ratio,
        ),
        SETTINGS_AT_START.ball_speed_meters_per_second,
    );

    run_update_with_frames(&mut game, &[&[InputCommand::QuitRequested]]);

    const EXPECTED_QUIT_REQUESTED: bool = true;
    assert_eq!(
        game.quit_requested, EXPECTED_QUIT_REQUESTED,
        "that quit is requested after the escape key in the game scene should be {EXPECTED_QUIT_REQUESTED}, it is {}",
        game.quit_requested
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_BALL_COLLIDER: ICircle = ICircle {
        center: IVec2::new(CURRENT_BALL_START_X, CURRENT_BALL_START_Y),
        radius: meters(0.16),
    };
    assert_eq!(
        world_state.ball.collider, EXPECTED_BALL_COLLIDER,
        "the ball should stay at {EXPECTED_BALL_COLLIDER:?} in the tick of the escape key, it is at {:?}",
        world_state.ball.collider
    );
}

#[test]
fn scene_assert_that_level_goes_below_lowest_level_when_ai_wins_at_lowest_level() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    game.level = SETTINGS_AT_START.lowest_level;
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_PLAYER,
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .y,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    const EXPECTED_LEVEL: i32 = 0;
    assert_eq!(
        game.level, EXPECTED_LEVEL,
        "the level below the lowest should be {EXPECTED_LEVEL}, it is {}",
        game.level
    );
}

#[test]
fn scene_assert_that_level_is_changed_when_game_is_lost() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    game.level = SETTINGS_AT_START.lowest_level;
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_PLAYER,
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .y,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    let level_before_the_tick = game.level;
    run_update_with_frames(&mut game, &[&[]]);

    let the_level_changed = game.level != level_before_the_tick;

    const EXPECTED_THE_LEVEL_CHANGED: bool = true;
    assert_eq!(
        the_level_changed, EXPECTED_THE_LEVEL_CHANGED,
        "that the level changed from {level_before_the_tick} when the game is lost should be {EXPECTED_THE_LEVEL_CHANGED}, it is {the_level_changed} at {}",
        game.level
    );
}

#[test]
fn scene_assert_that_lost_game_still_shows_one_tick_before_collapse_ends() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    if read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    )
    .is_none()
    {
        return;
    }

    game.level = SETTINGS_AT_START.lowest_level - 1;
    game.status = GameStatusKind::Lost;

    run_update_with_frames(&mut game, &[&[InputCommand::KeyChoose]]);

    const CURRENT_TICKS_OF_THE_COLLAPSE_BEFORE_THE_SWITCH: i32 = SCENE_GAME_COLLAPSE_TICKS - 1;
    run_update_with_commands(
        &mut game,
        &[],
        CURRENT_TICKS_OF_THE_COLLAPSE_BEFORE_THE_SWITCH.unsigned_abs(),
    );

    const EXPECTED_STATUS: GameStatusKind = GameStatusKind::Lost;
    assert_eq!(
        game.status, EXPECTED_STATUS,
        "the status of the lost game one tick before the collapse ends should be {EXPECTED_STATUS:?}, it is {:?}",
        game.status
    );
}

#[test]
fn scene_assert_that_no_sound_plays_when_ball_misses_player_paddle() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_DIRECTION_LEFT_AND_UP: IVec2 = IVec2::new(-1, -1);
    let velocity_of_the_ball = calculate_velocity_of_ball(
        SETTINGS_AT_START.ball_speed_meters_per_second,
        CURRENT_DIRECTION_LEFT_AND_UP,
        SETTINGS_AT_START.ball_direction_ratio,
    );
    let collider_of_the_player_paddle = world_state.player_paddle.collider;
    let radius_of_the_ball = calculate_radius_of_ball(SETTINGS_AT_START.ball_size);
    let distance_per_tick_x_of_the_ball = calculate_distance_per_tick(velocity_of_the_ball.x.abs());

    const CURRENT_GAP_ABOVE_THE_PLAYER_PADDLE: i32 = meters(0.5);
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                collider_of_the_player_paddle.x
                    + collider_of_the_player_paddle.w
                    + distance_per_tick_x_of_the_ball
                    + distance_per_tick_x_of_the_ball / 2
                    + radius_of_the_ball,
                collider_of_the_player_paddle.y
                    - radius_of_the_ball
                    - CURRENT_GAP_ABOVE_THE_PLAYER_PADDLE,
            ),
            radius_of_the_ball,
        ),
        velocity_of_the_ball,
        SETTINGS_AT_START.ball_speed_meters_per_second,
    );

    run_update_with_frames(&mut game, &[&[], &[]]);

    let sounds_to_play = game.sounds.each_ref().map(|sound| sound.to_play);
    const EXPECTED_SOUNDS_TO_PLAY: [bool; SOUND_KIND_COUNT] = [false; SOUND_KIND_COUNT];
    assert_eq!(
        sounds_to_play, EXPECTED_SOUNDS_TO_PLAY,
        "the sounds to play after the ball passes above the player paddle should be {EXPECTED_SOUNDS_TO_PLAY:?}, they are {sounds_to_play:?}"
    );
}

#[test]
fn scene_assert_that_p_key_pauses_world_of_game_screen() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_DIRECTION_RIGHT_AND_DOWN: IVec2 = IVec2::new(1, 1);
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(CURRENT_BALL_START_X, CURRENT_BALL_START_Y),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        calculate_velocity_of_ball(
            SETTINGS_AT_START.ball_speed_meters_per_second,
            CURRENT_DIRECTION_RIGHT_AND_DOWN,
            SETTINGS_AT_START.ball_direction_ratio,
        ),
        SETTINGS_AT_START.ball_speed_meters_per_second,
    );

    run_update_with_frames(
        &mut game,
        &[&[InputCommand::RequestPauseOnOff], &[], &[], &[]],
    );

    if read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    )
    .is_none()
    {
        return;
    }

    const EXPECTED_STATUS: GameStatusKind = GameStatusKind::Paused;
    assert_eq!(
        game.status, EXPECTED_STATUS,
        "the status of the game after the p key should be {EXPECTED_STATUS:?}, it is {:?}",
        game.status
    );
}

#[test]
fn scene_assert_that_p_key_stops_ball_while_paused() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_DIRECTION_RIGHT_AND_DOWN: IVec2 = IVec2::new(1, 1);
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(CURRENT_BALL_START_X, CURRENT_BALL_START_Y),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        calculate_velocity_of_ball(
            SETTINGS_AT_START.ball_speed_meters_per_second,
            CURRENT_DIRECTION_RIGHT_AND_DOWN,
            SETTINGS_AT_START.ball_direction_ratio,
        ),
        SETTINGS_AT_START.ball_speed_meters_per_second,
    );

    run_update_with_frames(
        &mut game,
        &[&[InputCommand::RequestPauseOnOff], &[], &[], &[]],
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_BALL_COLLIDER: ICircle = ICircle {
        center: IVec2::new(CURRENT_BALL_START_X, CURRENT_BALL_START_Y),
        radius: meters(0.16),
    };
    assert_eq!(
        world_state.ball.collider, EXPECTED_BALL_COLLIDER,
        "the ball should stay at {EXPECTED_BALL_COLLIDER:?} while the game is paused, it is at {:?}",
        world_state.ball.collider
    );
}

#[test]
fn scene_assert_that_paddle_hit_sound_plays_when_ball_hits_player_paddle() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_DIRECTION_LEFT_AND_DOWN: IVec2 = IVec2::new(-1, 1);
    let velocity_of_the_ball = calculate_velocity_of_ball(
        SETTINGS_AT_START.ball_speed_meters_per_second,
        CURRENT_DIRECTION_LEFT_AND_DOWN,
        SETTINGS_AT_START.ball_direction_ratio,
    );
    let radius_of_the_ball = calculate_radius_of_ball(SETTINGS_AT_START.ball_size);
    let distance_per_tick_x_of_the_ball = calculate_distance_per_tick(velocity_of_the_ball.x.abs());
    let gap_of_one_and_a_half_ticks =
        distance_per_tick_x_of_the_ball + distance_per_tick_x_of_the_ball / 2;
    let collider_of_the_player_paddle = world_state.player_paddle.collider;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                collider_of_the_player_paddle.x
                    + collider_of_the_player_paddle.w
                    + gap_of_one_and_a_half_ticks
                    + radius_of_the_ball,
                calculate_center_collider(collider_of_the_player_paddle).y,
            ),
            radius_of_the_ball,
        ),
        velocity_of_the_ball,
        SETTINGS_AT_START.ball_speed_meters_per_second,
    );

    run_update_with_frames(&mut game, &[&[], &[]]);

    if read_scene_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    )
    .is_none()
    {
        return;
    }

    const EXPECTED_SOUND: SoundKind = SoundKind::PaddleHitPlayer;
    assert!(
        is_sound_to_play(&game.sounds, EXPECTED_SOUND),
        "the sounds to play after the ball hits the player paddle should hold {EXPECTED_SOUND:?}, they are {:?}",
        game.sounds.each_ref().map(|sound| sound.to_play)
    );
}

#[test]
fn scene_assert_that_player_bloom_fades_after_ball_hits_player_paddle() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_DIRECTION_LEFT_AND_DOWN: IVec2 = IVec2::new(-1, 1);
    let velocity_of_the_ball = calculate_velocity_of_ball(
        SETTINGS_AT_START.ball_speed_meters_per_second,
        CURRENT_DIRECTION_LEFT_AND_DOWN,
        SETTINGS_AT_START.ball_direction_ratio,
    );
    let radius_of_the_ball = calculate_radius_of_ball(SETTINGS_AT_START.ball_size);
    let distance_per_tick_x_of_the_ball = calculate_distance_per_tick(velocity_of_the_ball.x.abs());
    let gap_of_one_and_a_half_ticks =
        distance_per_tick_x_of_the_ball + distance_per_tick_x_of_the_ball / 2;
    let collider_of_the_player_paddle = world_state.player_paddle.collider;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                collider_of_the_player_paddle.x
                    + collider_of_the_player_paddle.w
                    + gap_of_one_and_a_half_ticks
                    + radius_of_the_ball,
                calculate_center_collider(collider_of_the_player_paddle).y,
            ),
            radius_of_the_ball,
        ),
        velocity_of_the_ball,
        SETTINGS_AT_START.ball_speed_meters_per_second,
    );

    run_update_with_frames(&mut game, &[&[], &[], &[], &[]]);

    let Some(scene_state) = read_scene_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_BLOOM_TWO_TICKS_AFTER_THE_HIT: i32 = 514;
    assert_eq!(
        scene_state.player_bloom, EXPECTED_BLOOM_TWO_TICKS_AFTER_THE_HIT,
        "the bloom of the player paddle two ticks after the ball hit it should be {EXPECTED_BLOOM_TWO_TICKS_AFTER_THE_HIT}, it is {}",
        scene_state.player_bloom
    );
}

#[test]
fn scene_assert_that_player_paddle_brakes_when_down_key_is_held_after_moving_up() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.player_paddle = Paddle::new(
        IRect::new(
            SETTINGS_AT_START.paddle_margin_x,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.paddle_speed_meters_per_second,
        0,
    );

    run_update_with_frames(
        &mut game,
        &[&[InputCommand::KeyMoveUp], &[InputCommand::KeyMoveDown]],
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_VELOCITY: IVec2 = IVec2::new(0, 0);
    assert_eq!(
        world_state.player_paddle.velocity, EXPECTED_VELOCITY,
        "the velocity of the player paddle after the brake tick should be {EXPECTED_VELOCITY}, it is {}",
        world_state.player_paddle.velocity
    );
}

#[test]
fn scene_assert_that_player_paddle_does_not_bloom_when_ball_hits_ai_paddle() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_DIRECTION_RIGHT_AND_DOWN: IVec2 = IVec2::new(1, 1);
    let velocity_of_the_ball = calculate_velocity_of_ball(
        SETTINGS_AT_START.ball_speed_meters_per_second,
        CURRENT_DIRECTION_RIGHT_AND_DOWN,
        SETTINGS_AT_START.ball_direction_ratio,
    );
    let radius_of_the_ball = calculate_radius_of_ball(SETTINGS_AT_START.ball_size);
    let distance_per_tick_x_of_the_ball = calculate_distance_per_tick(velocity_of_the_ball.x.abs());
    let gap_of_one_and_a_half_ticks =
        distance_per_tick_x_of_the_ball + distance_per_tick_x_of_the_ball / 2;
    let collider_of_the_ai_paddle = world_state.ai_paddle.collider;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                collider_of_the_ai_paddle.x - gap_of_one_and_a_half_ticks - radius_of_the_ball,
                calculate_center_collider(collider_of_the_ai_paddle).y,
            ),
            radius_of_the_ball,
        ),
        velocity_of_the_ball,
        SETTINGS_AT_START.ball_speed_meters_per_second,
    );

    run_update_with_frames(&mut game, &[&[], &[], &[], &[]]);

    let Some(scene_state) = read_scene_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_PLAYER_BLOOM: i32 = 0;
    assert_eq!(
        scene_state.player_bloom, EXPECTED_PLAYER_BLOOM,
        "the bloom of the player paddle after the ball hit the ai paddle should be {EXPECTED_PLAYER_BLOOM}, it is {}",
        scene_state.player_bloom
    );
}

#[test]
fn scene_assert_that_player_paddle_gains_downward_velocity_when_down_key_is_held_twice() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.player_paddle = Paddle::new(
        IRect::new(
            SETTINGS_AT_START.paddle_margin_x,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.paddle_speed_meters_per_second,
        0,
    );

    run_update_with_frames(
        &mut game,
        &[
            &[InputCommand::KeyMoveUp],
            &[InputCommand::KeyMoveDown],
            &[InputCommand::KeyMoveDown],
        ],
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_VELOCITY: IVec2 = IVec2::new(
        0,
        EXPECTED_PADDLE_SPEED_Y_AFTER_ONE_RAMP_TICK_AT_6_METERS_PER_SECOND,
    );
    assert_eq!(
        world_state.player_paddle.velocity, EXPECTED_VELOCITY,
        "the velocity of the player paddle after the ticks should be {EXPECTED_VELOCITY}, it is {}",
        world_state.player_paddle.velocity
    );
}

#[test]
fn scene_assert_that_player_paddle_gains_upward_velocity_when_up_key_is_held() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.player_paddle = Paddle::new(
        IRect::new(
            SETTINGS_AT_START.paddle_margin_x,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.paddle_speed_meters_per_second,
        0,
    );

    run_update_with_frames(&mut game, &[&[InputCommand::KeyMoveUp]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_VELOCITY: IVec2 = IVec2::new(
        0,
        -EXPECTED_PADDLE_SPEED_Y_AFTER_ONE_RAMP_TICK_AT_6_METERS_PER_SECOND,
    );
    assert_eq!(
        world_state.player_paddle.velocity, EXPECTED_VELOCITY,
        "the velocity of the player paddle after the up tick should be {EXPECTED_VELOCITY}, it is {}",
        world_state.player_paddle.velocity
    );
}

#[test]
fn scene_assert_that_player_paddle_has_correct_speed_when_level_starts() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    game.wins = SETTINGS_AT_START.wins_per_level - 1;
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.player_paddle.speed = CURRENT_PLAYER_SPEED;
    world_state_at_the_start.ai_paddle.speed = CURRENT_AI_SPEED_AT_THE_FIRST_LEVEL;
    world_state_at_the_start.player_paddle.collider = IRect::new(
        SETTINGS_AT_START.paddle_margin_x,
        CURRENT_PADDLE_START_Y,
        SETTINGS_AT_START.paddle_width,
        SETTINGS_AT_START.paddle_height,
    );
    world_state_at_the_start.ai_paddle.collider = IRect::new(
        CURRENT_AI_PADDLE_X,
        CURRENT_PADDLE_START_Y,
        SETTINGS_AT_START.paddle_width,
        SETTINGS_AT_START.paddle_height,
    );

    const CURRENT_BALL_Y_LEVEL_WITH_THE_AI_PADDLE: i32 = CURRENT_PADDLE_START_Y + METER;
    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_AI,
                CURRENT_BALL_Y_LEVEL_WITH_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_PLAYER_SPEED_AT_EVERY_LEVEL: i32 = 6 * METER;
    assert_eq!(
        world_state.player_paddle.speed, EXPECTED_PLAYER_SPEED_AT_EVERY_LEVEL,
        "the speed of the player paddle when the level starts should be {EXPECTED_PLAYER_SPEED_AT_EVERY_LEVEL}, it is {}",
        world_state.player_paddle.speed
    );
}

#[test]
fn scene_assert_that_player_paddle_keeps_its_speed_when_down_key_is_held_after_moving_up() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.player_paddle = Paddle::new(
        IRect::new(
            SETTINGS_AT_START.paddle_margin_x,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.paddle_speed_meters_per_second,
        0,
    );

    run_update_with_frames(
        &mut game,
        &[&[InputCommand::KeyMoveUp], &[InputCommand::KeyMoveDown]],
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_PADDLE_SPEED: i32 = 6 * METER;
    assert_eq!(
        world_state.player_paddle.speed, EXPECTED_PADDLE_SPEED,
        "the speed of the player paddle after the brake tick should be {EXPECTED_PADDLE_SPEED}, it is {}",
        world_state.player_paddle.speed
    );
}

#[test]
fn scene_assert_that_player_paddle_keeps_its_speed_when_down_key_is_held_twice() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.player_paddle = Paddle::new(
        IRect::new(
            SETTINGS_AT_START.paddle_margin_x,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.paddle_speed_meters_per_second,
        0,
    );

    run_update_with_frames(
        &mut game,
        &[
            &[InputCommand::KeyMoveUp],
            &[InputCommand::KeyMoveDown],
            &[InputCommand::KeyMoveDown],
        ],
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_PADDLE_SPEED: i32 = 6 * METER;
    assert_eq!(
        world_state.player_paddle.speed, EXPECTED_PADDLE_SPEED,
        "the speed of the player paddle after the ticks should be {EXPECTED_PADDLE_SPEED}, it is {}",
        world_state.player_paddle.speed
    );
}

#[test]
fn scene_assert_that_player_paddle_keeps_its_speed_when_up_key_is_held() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.player_paddle = Paddle::new(
        IRect::new(
            SETTINGS_AT_START.paddle_margin_x,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.paddle_speed_meters_per_second,
        0,
    );

    run_update_with_frames(&mut game, &[&[InputCommand::KeyMoveUp]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_PADDLE_SPEED: i32 = 6 * METER;
    assert_eq!(
        world_state.player_paddle.speed, EXPECTED_PADDLE_SPEED,
        "the speed of the player paddle after the up tick should be {EXPECTED_PADDLE_SPEED}, it is {}",
        world_state.player_paddle.speed
    );
}

#[test]
fn scene_assert_that_player_paddle_moves_down_when_down_key_is_held_twice() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.player_paddle = Paddle::new(
        IRect::new(
            SETTINGS_AT_START.paddle_margin_x,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.paddle_speed_meters_per_second,
        0,
    );

    run_update_with_frames(
        &mut game,
        &[
            &[InputCommand::KeyMoveUp],
            &[InputCommand::KeyMoveDown],
            &[InputCommand::KeyMoveDown],
        ],
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_COLLIDER: IRect = IRect {
        x: meters(0.6),
        y: CURRENT_PADDLE_START_Y,
        w: meters(0.32),
        h: 2 * METER,
    };
    assert_eq!(
        world_state.player_paddle.collider, EXPECTED_COLLIDER,
        "the collider of the player paddle after the ticks should be {EXPECTED_COLLIDER:?}, it is {:?}",
        world_state.player_paddle.collider
    );
}

#[test]
fn scene_assert_that_player_paddle_moves_up_when_up_key_is_held() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.player_paddle = Paddle::new(
        IRect::new(
            SETTINGS_AT_START.paddle_margin_x,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.paddle_speed_meters_per_second,
        0,
    );

    run_update_with_frames(&mut game, &[&[InputCommand::KeyMoveUp]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    let expected_collider = IRect::new(
        meters(0.6),
        calculate_paddle_y_after_one_ramp_tick(
            -EXPECTED_PADDLE_SPEED_Y_AFTER_ONE_RAMP_TICK_AT_6_METERS_PER_SECOND,
        ),
        meters(0.32),
        2 * METER,
    );
    assert_eq!(
        world_state.player_paddle.collider, expected_collider,
        "the collider of the player paddle after the up tick should be {expected_collider:?}, it is {:?}",
        world_state.player_paddle.collider
    );
}

#[test]
fn scene_assert_that_player_paddle_ramp_falls_to_0_when_down_key_is_held_after_moving_up() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.player_paddle = Paddle::new(
        IRect::new(
            SETTINGS_AT_START.paddle_margin_x,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.paddle_speed_meters_per_second,
        0,
    );

    run_update_with_frames(
        &mut game,
        &[&[InputCommand::KeyMoveUp], &[InputCommand::KeyMoveDown]],
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_RAMP_PROGRESS: i32 = 0;
    assert_eq!(
        world_state.player_paddle.ramp_progress, EXPECTED_RAMP_PROGRESS,
        "the ramp progress of the player paddle after the brake tick should be {EXPECTED_RAMP_PROGRESS}, it is {}",
        world_state.player_paddle.ramp_progress
    );
}

#[test]
fn scene_assert_that_player_paddle_ramp_stays_0_when_level_starts() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    game.wins = SETTINGS_AT_START.wins_per_level - 1;
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.player_paddle.speed = CURRENT_PLAYER_SPEED;
    world_state_at_the_start.ai_paddle.speed = CURRENT_AI_SPEED_AT_THE_FIRST_LEVEL;
    world_state_at_the_start.player_paddle.collider = IRect::new(
        SETTINGS_AT_START.paddle_margin_x,
        CURRENT_PADDLE_START_Y,
        SETTINGS_AT_START.paddle_width,
        SETTINGS_AT_START.paddle_height,
    );
    world_state_at_the_start.ai_paddle.collider = IRect::new(
        CURRENT_AI_PADDLE_X,
        CURRENT_PADDLE_START_Y,
        SETTINGS_AT_START.paddle_width,
        SETTINGS_AT_START.paddle_height,
    );

    const CURRENT_BALL_Y_LEVEL_WITH_THE_AI_PADDLE: i32 = CURRENT_PADDLE_START_Y + METER;
    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_AI,
                CURRENT_BALL_Y_LEVEL_WITH_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_RAMP_PROGRESS: i32 = 0;
    assert_eq!(
        world_state.player_paddle.ramp_progress, EXPECTED_RAMP_PROGRESS,
        "the ramp progress of the player paddle when the level starts should be {EXPECTED_RAMP_PROGRESS}, it is {}",
        world_state.player_paddle.ramp_progress
    );
}

#[test]
fn scene_assert_that_player_paddle_ramps_up_when_down_key_is_held_twice() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.player_paddle = Paddle::new(
        IRect::new(
            SETTINGS_AT_START.paddle_margin_x,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.paddle_speed_meters_per_second,
        0,
    );

    run_update_with_frames(
        &mut game,
        &[
            &[InputCommand::KeyMoveUp],
            &[InputCommand::KeyMoveDown],
            &[InputCommand::KeyMoveDown],
        ],
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    assert_eq!(
        world_state.player_paddle.ramp_progress, EXPECTED_RAMP_AFTER_ONE_TICK,
        "the ramp progress of the player paddle after the ticks should be {EXPECTED_RAMP_AFTER_ONE_TICK}, it is {}",
        world_state.player_paddle.ramp_progress
    );
}

#[test]
fn scene_assert_that_player_paddle_ramps_up_when_up_key_is_held() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.player_paddle = Paddle::new(
        IRect::new(
            SETTINGS_AT_START.paddle_margin_x,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.paddle_speed_meters_per_second,
        0,
    );

    run_update_with_frames(&mut game, &[&[InputCommand::KeyMoveUp]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    assert_eq!(
        world_state.player_paddle.ramp_progress, EXPECTED_RAMP_AFTER_ONE_TICK,
        "the ramp progress of the player paddle after the up tick should be {EXPECTED_RAMP_AFTER_ONE_TICK}, it is {}",
        world_state.player_paddle.ramp_progress
    );
}

#[test]
fn scene_assert_that_player_paddle_stands_still_when_level_starts() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    game.wins = SETTINGS_AT_START.wins_per_level - 1;
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.player_paddle.speed = CURRENT_PLAYER_SPEED;
    world_state_at_the_start.ai_paddle.speed = CURRENT_AI_SPEED_AT_THE_FIRST_LEVEL;
    world_state_at_the_start.player_paddle.collider = IRect::new(
        SETTINGS_AT_START.paddle_margin_x,
        CURRENT_PADDLE_START_Y,
        SETTINGS_AT_START.paddle_width,
        SETTINGS_AT_START.paddle_height,
    );
    world_state_at_the_start.ai_paddle.collider = IRect::new(
        CURRENT_AI_PADDLE_X,
        CURRENT_PADDLE_START_Y,
        SETTINGS_AT_START.paddle_width,
        SETTINGS_AT_START.paddle_height,
    );

    const CURRENT_BALL_Y_LEVEL_WITH_THE_AI_PADDLE: i32 = CURRENT_PADDLE_START_Y + METER;
    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_AI,
                CURRENT_BALL_Y_LEVEL_WITH_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_VELOCITY: IVec2 = IVec2::new(0, 0);
    assert_eq!(
        world_state.player_paddle.velocity, EXPECTED_VELOCITY,
        "the velocity of the player paddle when the level starts should be {EXPECTED_VELOCITY}, it is {}",
        world_state.player_paddle.velocity
    );
}

#[test]
fn scene_assert_that_player_paddle_stands_still_while_game_is_lost() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_of_the_lost_game) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    game.level = SETTINGS_AT_START.lowest_level - 1;
    game.status = GameStatusKind::Lost;

    let player_paddle_of_the_lost_game = world_state_of_the_lost_game.player_paddle;

    const CURRENT_STEPS_OF_THE_LOST_GAME: u32 = 5;
    run_update_with_commands(
        &mut game,
        &[InputCommand::KeyMoveUp],
        CURRENT_STEPS_OF_THE_LOST_GAME,
    );

    let Some(world_state_at_the_end) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    assert_eq!(
        world_state_at_the_end.player_paddle, player_paddle_of_the_lost_game,
        "the player paddle of the unpaused lost game should stay {player_paddle_of_the_lost_game:?} while the up key is held, it is {:?}",
        world_state_at_the_end.player_paddle
    );
}

#[test]
fn scene_assert_that_player_paddle_stays_in_place_when_level_starts() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    game.wins = SETTINGS_AT_START.wins_per_level - 1;
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.player_paddle.speed = CURRENT_PLAYER_SPEED;
    world_state_at_the_start.ai_paddle.speed = CURRENT_AI_SPEED_AT_THE_FIRST_LEVEL;
    world_state_at_the_start.player_paddle.collider = IRect::new(
        SETTINGS_AT_START.paddle_margin_x,
        CURRENT_PADDLE_START_Y,
        SETTINGS_AT_START.paddle_width,
        SETTINGS_AT_START.paddle_height,
    );
    world_state_at_the_start.ai_paddle.collider = IRect::new(
        CURRENT_AI_PADDLE_X,
        CURRENT_PADDLE_START_Y,
        SETTINGS_AT_START.paddle_width,
        SETTINGS_AT_START.paddle_height,
    );

    const CURRENT_BALL_Y_LEVEL_WITH_THE_AI_PADDLE: i32 = CURRENT_PADDLE_START_Y + METER;
    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_AI,
                CURRENT_BALL_Y_LEVEL_WITH_THE_AI_PADDLE,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_COLLIDER: IRect = IRect {
        x: meters(0.6),
        y: CURRENT_PADDLE_START_Y,
        w: meters(0.32),
        h: 2 * METER,
    };
    assert_eq!(
        world_state.player_paddle.collider, EXPECTED_COLLIDER,
        "the collider of the player paddle when the level starts should be {EXPECTED_COLLIDER:?}, it is {:?}",
        world_state.player_paddle.collider
    );
}

#[test]
fn scene_assert_that_player_paddle_stays_where_it_brakes_when_down_key_is_held_after_moving_up() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.player_paddle = Paddle::new(
        IRect::new(
            SETTINGS_AT_START.paddle_margin_x,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.paddle_speed_meters_per_second,
        0,
    );

    run_update_with_frames(
        &mut game,
        &[&[InputCommand::KeyMoveUp], &[InputCommand::KeyMoveDown]],
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    let expected_collider = IRect::new(
        meters(0.6),
        calculate_paddle_y_after_one_ramp_tick(
            -EXPECTED_PADDLE_SPEED_Y_AFTER_ONE_RAMP_TICK_AT_6_METERS_PER_SECOND,
        ),
        meters(0.32),
        2 * METER,
    );
    assert_eq!(
        world_state.player_paddle.collider, expected_collider,
        "the collider of the player paddle after the brake tick should be {expected_collider:?}, it is {:?}",
        world_state.player_paddle.collider
    );
}

#[test]
fn scene_assert_that_player_paddle_stops_at_bottom_of_field() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.player_paddle = Paddle::new(
        IRect::new(
            SETTINGS_AT_START.paddle_margin_x,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.paddle_speed_meters_per_second,
        0,
    );

    const CURRENT_TICKS_OF_HOLDING_THE_KEY: u32 = 5 * TICKS_PER_SECOND.unsigned_abs();
    run_update_with_commands(
        &mut game,
        &[InputCommand::KeyMoveDown],
        CURRENT_TICKS_OF_HOLDING_THE_KEY,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_COLLIDER: IRect = IRect {
        x: meters(0.6),
        y: meters(8.8),
        w: meters(0.32),
        h: 2 * METER,
    };
    assert_eq!(
        world_state.player_paddle.collider, EXPECTED_COLLIDER,
        "the collider of the player paddle after the down key is held long enough should be {EXPECTED_COLLIDER:?} at the bottom of the field, it is {:?}",
        world_state.player_paddle.collider
    );
}

#[test]
fn scene_assert_that_player_paddle_stops_at_top_of_field() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state_at_the_start.player_paddle = Paddle::new(
        IRect::new(
            SETTINGS_AT_START.paddle_margin_x,
            CURRENT_PADDLE_START_Y,
            SETTINGS_AT_START.paddle_width,
            SETTINGS_AT_START.paddle_height,
        ),
        IVec2::new(0, 0),
        SETTINGS_AT_START.paddle_speed_meters_per_second,
        0,
    );

    const CURRENT_TICKS_OF_HOLDING_THE_KEY: u32 = 5 * TICKS_PER_SECOND.unsigned_abs();
    run_update_with_commands(
        &mut game,
        &[InputCommand::KeyMoveUp],
        CURRENT_TICKS_OF_HOLDING_THE_KEY,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_COLLIDER: IRect = IRect {
        x: meters(0.6),
        y: 0,
        w: meters(0.32),
        h: 2 * METER,
    };
    assert_eq!(
        world_state.player_paddle.collider, EXPECTED_COLLIDER,
        "the collider of the player paddle after the up key is held long enough should be {EXPECTED_COLLIDER:?} at the top of the field, it is {:?}",
        world_state.player_paddle.collider
    );
}

#[test]
fn scene_assert_that_player_will_lose_when_level_is_below_lowest_level() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    game.level = SETTINGS_AT_START.lowest_level;
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_PLAYER,
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .y,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    const EXPECTED_STATUS: GameStatusKind = GameStatusKind::Lost;
    assert_eq!(
        game.status, EXPECTED_STATUS,
        "the status of the game below the lowest level should be {EXPECTED_STATUS:?}, it is {:?}",
        game.status
    );
}

#[test]
fn scene_assert_that_progress_stays_while_game_is_lost() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_of_the_lost_game) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    game.level = SETTINGS_AT_START.lowest_level - 1;
    game.status = GameStatusKind::Lost;

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state_of_the_lost_game.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_AI,
                world_state_of_the_lost_game.ball.collider.center.y,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );
    let status_of_the_lost_game = game.status;
    let goals_ai_of_the_lost_game = game.goals_ai;
    let goals_player_of_the_lost_game = game.goals_player;
    let scorer_of_the_lost_game = game.scorer;
    let level_of_the_lost_game = game.level;
    let wins_of_the_lost_game = game.wins;

    const CURRENT_STEPS_OF_THE_LOST_GAME: u32 = 5;
    run_update_with_commands(&mut game, &[], CURRENT_STEPS_OF_THE_LOST_GAME);

    let Some(_) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    assert_eq!(
        game.status, status_of_the_lost_game,
        "the status of the unpaused lost game with the ball behind the ai should stay {status_of_the_lost_game:?}, it is {:?}",
        game.status
    );
    assert_eq!(
        game.goals_ai, goals_ai_of_the_lost_game,
        "the goals of the ai of the unpaused lost game with the ball behind the ai should stay {goals_ai_of_the_lost_game}, they are {}",
        game.goals_ai
    );
    assert_eq!(
        game.goals_player, goals_player_of_the_lost_game,
        "the goals of the player of the unpaused lost game with the ball behind the ai should stay {goals_player_of_the_lost_game}, they are {}",
        game.goals_player
    );
    assert_eq!(
        game.scorer, scorer_of_the_lost_game,
        "the scorer of the unpaused lost game with the ball behind the ai should stay {scorer_of_the_lost_game:?}, it is {:?}",
        game.scorer
    );
    assert_eq!(
        game.level, level_of_the_lost_game,
        "the level of the unpaused lost game with the ball behind the ai should stay {level_of_the_lost_game}, it is {}",
        game.level
    );
    assert_eq!(
        game.wins, wins_of_the_lost_game,
        "the wins of the unpaused lost game with the ball behind the ai should stay {wins_of_the_lost_game}, they are {}",
        game.wins
    );
}

#[test]
fn scene_assert_that_second_p_key_continues_world_of_game_screen() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_DIRECTION_RIGHT_AND_DOWN: IVec2 = IVec2::new(1, 1);
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(CURRENT_BALL_START_X, CURRENT_BALL_START_Y),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        calculate_velocity_of_ball(
            SETTINGS_AT_START.ball_speed_meters_per_second,
            CURRENT_DIRECTION_RIGHT_AND_DOWN,
            SETTINGS_AT_START.ball_direction_ratio,
        ),
        SETTINGS_AT_START.ball_speed_meters_per_second,
    );

    run_update_with_frames(
        &mut game,
        &[
            &[InputCommand::RequestPauseOnOff],
            &[InputCommand::RequestPauseOnOff],
        ],
    );

    let Some(_) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_STATUS: GameStatusKind = GameStatusKind::Playing;
    assert_eq!(
        game.status, EXPECTED_STATUS,
        "the status of the game after the second p key should be {EXPECTED_STATUS:?}, it is {:?}",
        game.status
    );
}

#[test]
fn scene_assert_that_second_p_key_moves_ball_again() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state_at_the_start) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_DIRECTION_RIGHT_AND_DOWN: IVec2 = IVec2::new(1, 1);
    world_state_at_the_start.ball = Ball::new(
        ICircle::new(
            IVec2::new(CURRENT_BALL_START_X, CURRENT_BALL_START_Y),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        calculate_velocity_of_ball(
            SETTINGS_AT_START.ball_speed_meters_per_second,
            CURRENT_DIRECTION_RIGHT_AND_DOWN,
            SETTINGS_AT_START.ball_direction_ratio,
        ),
        SETTINGS_AT_START.ball_speed_meters_per_second,
    );

    run_update_with_frames(
        &mut game,
        &[
            &[InputCommand::RequestPauseOnOff],
            &[InputCommand::RequestPauseOnOff],
        ],
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_BALL_COLLIDER_LEFT_BEHIND: ICircle = ICircle {
        center: IVec2::new(CURRENT_BALL_START_X, CURRENT_BALL_START_Y),
        radius: meters(0.16),
    };
    assert!(
        world_state.ball.collider != EXPECTED_BALL_COLLIDER_LEFT_BEHIND,
        "the ball should move away from {EXPECTED_BALL_COLLIDER_LEFT_BEHIND:?} after the game continues, it is at {:?}",
        world_state.ball.collider
    );
}

#[test]
fn scene_assert_that_serve_after_goal_follows_serve_rule_when_game_is_paused_and_continued() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state.player_paddle.speed = CURRENT_PLAYER_SPEED;
    world_state.ai_paddle.speed = CURRENT_AI_SPEED_AT_THE_FIRST_LEVEL;
    world_state.ball.current_speed = CURRENT_BALL_SPEED;

    const CURRENT_BALL_Y: i32 = 3 * METER;
    world_state.ball.collider.center = IVec2::new(CURRENT_BALL_X_BEHIND_THE_AI, CURRENT_BALL_Y);
    run_update_with_frames(
        &mut game,
        &[
            &[],
            &[InputCommand::RequestPauseOnOff],
            &[InputCommand::RequestPauseOnOff],
        ],
    );

    let Some(world_state_at_the_end) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_VELOCITY_X_OF_THE_SERVE_AFTER_THE_FIRST_GOAL: i32 = -5 * METER;
    assert_eq!(
        world_state_at_the_end.ball.velocity.x,
        EXPECTED_VELOCITY_X_OF_THE_SERVE_AFTER_THE_FIRST_GOAL,
        "the horizontal velocity of the serve after the first goal, a pause and a continue should be {EXPECTED_VELOCITY_X_OF_THE_SERVE_AFTER_THE_FIRST_GOAL} to the left, it is {}",
        world_state_at_the_end.ball.velocity.x
    );
}

#[test]
fn scene_assert_that_serve_direction_alternates_with_goals() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    world_state.player_paddle.speed = CURRENT_PLAYER_SPEED;
    world_state.ai_paddle.speed = CURRENT_AI_SPEED_AT_THE_FIRST_LEVEL;
    world_state.ball.current_speed = CURRENT_BALL_SPEED;

    const CURRENT_BALL_Y: i32 = 3 * METER;
    world_state.ball.collider.center = IVec2::new(CURRENT_BALL_X_BEHIND_THE_AI, CURRENT_BALL_Y);
    run_update_with_frames(&mut game, &[&[], &[]]);

    let Some(world_state_after_the_first_serve) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    world_state_after_the_first_serve.ball.collider.center =
        IVec2::new(CURRENT_BALL_X_BEHIND_THE_AI, CURRENT_BALL_Y);
    run_update_with_frames(&mut game, &[&[], &[]]);

    let Some(world_state_at_the_end) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_VELOCITY_X_OF_THE_SECOND_SERVE: i32 = 5 * METER;
    assert_eq!(
        world_state_at_the_end.ball.velocity.x, EXPECTED_VELOCITY_X_OF_THE_SECOND_SERVE,
        "the horizontal velocity of the serve after the second goal should be {EXPECTED_VELOCITY_X_OF_THE_SECOND_SERVE}, the opposite of the serve after the first goal, it is {}",
        world_state_at_the_end.ball.velocity.x
    );
}

#[test]
fn scene_assert_that_shake_fades_after_ball_hits_player_paddle() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_DIRECTION_LEFT_AND_DOWN: IVec2 = IVec2::new(-1, 1);
    let velocity_of_the_ball = calculate_velocity_of_ball(
        SETTINGS_AT_START.ball_speed_meters_per_second,
        CURRENT_DIRECTION_LEFT_AND_DOWN,
        SETTINGS_AT_START.ball_direction_ratio,
    );
    let radius_of_the_ball = calculate_radius_of_ball(SETTINGS_AT_START.ball_size);
    let distance_per_tick_x_of_the_ball = calculate_distance_per_tick(velocity_of_the_ball.x.abs());
    let gap_of_one_and_a_half_ticks =
        distance_per_tick_x_of_the_ball + distance_per_tick_x_of_the_ball / 2;
    let collider_of_the_player_paddle = world_state.player_paddle.collider;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                collider_of_the_player_paddle.x
                    + collider_of_the_player_paddle.w
                    + gap_of_one_and_a_half_ticks
                    + radius_of_the_ball,
                calculate_center_collider(collider_of_the_player_paddle).y,
            ),
            radius_of_the_ball,
        ),
        velocity_of_the_ball,
        SETTINGS_AT_START.ball_speed_meters_per_second,
    );

    run_update_with_frames(&mut game, &[&[], &[], &[], &[]]);

    let Some(scene_state) = read_scene_state_in_game_scene(
        &mut game.current_scene,
        "the world is still in the game scene after the last frame",
    ) else {
        return;
    };

    const EXPECTED_SHAKE_TWO_TICKS_AFTER_THE_HIT: i32 = 640;
    assert_eq!(
        scene_state.shake, EXPECTED_SHAKE_TWO_TICKS_AFTER_THE_HIT,
        "the shake two ticks after the ball hit the player paddle should be {EXPECTED_SHAKE_TWO_TICKS_AFTER_THE_HIT}, it is {}",
        scene_state.shake
    );
}

#[test]
fn scene_assert_that_when_ai_wins_above_lowest_level_then_game_is_not_lost() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    game.level = SETTINGS_AT_START.lowest_level + 1;
    game.wins = SETTINGS_AT_START.wins_per_level - 1;
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_PLAYER,
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .y,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    const EXPECTED_STATUS: GameStatusKind = GameStatusKind::Playing;
    assert_eq!(
        game.status, EXPECTED_STATUS,
        "the status of the game one level above the lowest should be {EXPECTED_STATUS:?}, it is {:?}",
        game.status
    );
}

#[test]
fn scene_assert_that_when_ai_wins_then_level_goes_1_level_down() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    game.level = SETTINGS_AT_START.lowest_level + 1;
    game.wins = SETTINGS_AT_START.wins_per_level - 1;
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_PLAYER,
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .y,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    const EXPECTED_LEVEL: i32 = 1;
    assert_eq!(
        game.level, EXPECTED_LEVEL,
        "the level after the ai wins should be {EXPECTED_LEVEL}, it is {}",
        game.level
    );
}

#[test]
fn scene_assert_that_when_ai_wins_then_level_is_changed() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    game.level = SETTINGS_AT_START.lowest_level + 1;
    game.wins = SETTINGS_AT_START.wins_per_level - 1;
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_PLAYER,
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .y,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    let level_before_the_tick = game.level;
    run_update_with_frames(&mut game, &[&[]]);

    let the_level_changed = game.level != level_before_the_tick;

    const EXPECTED_THE_LEVEL_CHANGED: bool = true;
    assert_eq!(
        the_level_changed, EXPECTED_THE_LEVEL_CHANGED,
        "that the level changed from {level_before_the_tick} after the ai wins should be {EXPECTED_THE_LEVEL_CHANGED}, it is {the_level_changed} at {}",
        game.level
    );
}

#[test]
fn scene_assert_that_when_ai_wins_then_wins_reset_to_0() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    game.level = SETTINGS_AT_START.lowest_level + 1;
    game.wins = SETTINGS_AT_START.wins_per_level - 1;
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_PLAYER,
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .y,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    const EXPECTED_WINS: i32 = 0;
    assert_eq!(
        game.wins, EXPECTED_WINS,
        "the wins after the ai wins should be {EXPECTED_WINS}, they are {}",
        game.wins
    );
}

#[test]
fn scene_assert_that_when_ball_hits_collider_behind_ai_then_ai_does_not_win() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_AI,
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .y,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    const EXPECTED_SCORER: ScorerKind = ScorerKind::Player;
    assert_eq!(
        game.scorer, EXPECTED_SCORER,
        "the scorer after the ball hit the collider behind the ai should be {EXPECTED_SCORER:?}, it is {:?}",
        game.scorer
    );
}

#[test]
fn scene_assert_that_when_ball_hits_collider_behind_ai_then_ai_scores_no_goal() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_AI,
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .y,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    const EXPECTED_GOALS_OF_THE_AI: i32 = 0;
    assert_eq!(
        game.goals_ai, EXPECTED_GOALS_OF_THE_AI,
        "the goals of the ai after the ball hit the collider behind the ai should be {EXPECTED_GOALS_OF_THE_AI}, they are {}",
        game.goals_ai
    );
}

#[test]
fn scene_assert_that_when_ball_hits_collider_behind_ai_then_player_scores_a_goal() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_AI,
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .y,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    const EXPECTED_GOALS_OF_THE_PLAYER: i32 = 1;
    assert_eq!(
        game.goals_player, EXPECTED_GOALS_OF_THE_PLAYER,
        "the goals of the player after the ball hit the collider behind the ai should be {EXPECTED_GOALS_OF_THE_PLAYER}, they are {}",
        game.goals_player
    );
}

#[test]
fn scene_assert_that_when_ball_hits_collider_behind_ai_then_player_wins() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_AI,
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .y,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    const EXPECTED_SCORER: ScorerKind = ScorerKind::Player;
    assert_eq!(
        game.scorer, EXPECTED_SCORER,
        "the scorer after the ball hit the collider behind the ai should be {EXPECTED_SCORER:?}, it is {:?}",
        game.scorer
    );
}

#[test]
fn scene_assert_that_when_ball_hits_collider_behind_player_then_ai_scores_a_goal() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_PLAYER,
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .y,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    const EXPECTED_GOALS_OF_THE_AI: i32 = 1;
    assert_eq!(
        game.goals_ai, EXPECTED_GOALS_OF_THE_AI,
        "the goals of the ai after the ball hit the collider behind the player should be {EXPECTED_GOALS_OF_THE_AI}, they are {}",
        game.goals_ai
    );
}

#[test]
fn scene_assert_that_when_ball_hits_collider_behind_player_then_ai_wins() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_PLAYER,
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .y,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    const EXPECTED_SCORER: ScorerKind = ScorerKind::Ai;
    assert_eq!(
        game.scorer, EXPECTED_SCORER,
        "the scorer after the ball hit the collider behind the player should be {EXPECTED_SCORER:?}, it is {:?}",
        game.scorer
    );
}

#[test]
fn scene_assert_that_when_ball_hits_collider_behind_player_then_player_does_not_win() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_PLAYER,
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .y,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    const EXPECTED_SCORER: ScorerKind = ScorerKind::Ai;
    assert_eq!(
        game.scorer, EXPECTED_SCORER,
        "the scorer after the ball hit the collider behind the player should be {EXPECTED_SCORER:?}, it is {:?}",
        game.scorer
    );
}

#[test]
fn scene_assert_that_when_ball_hits_collider_behind_player_then_player_scores_no_goal() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_PLAYER,
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .y,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    const EXPECTED_GOALS_OF_THE_PLAYER: i32 = 0;
    assert_eq!(
        game.goals_player, EXPECTED_GOALS_OF_THE_PLAYER,
        "the goals of the player after the ball hit the collider behind the player should be {EXPECTED_GOALS_OF_THE_PLAYER}, they are {}",
        game.goals_player
    );
}

#[test]
fn scene_assert_that_when_player_wins_3_times_then_game_is_not_lost() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    game.wins = SETTINGS_AT_START.wins_per_level - 1;
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_AI,
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .y,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    const EXPECTED_STATUS: GameStatusKind = GameStatusKind::Playing;
    assert_eq!(
        game.status, EXPECTED_STATUS,
        "the status of the game after the level rose should be {EXPECTED_STATUS:?}, it is {:?}",
        game.status
    );
}

#[test]
fn scene_assert_that_when_player_wins_3_times_then_level_goes_1_level_higher() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    game.wins = SETTINGS_AT_START.wins_per_level - 1;
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_AI,
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .y,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    const EXPECTED_LEVEL: i32 = 2;
    assert_eq!(
        game.level, EXPECTED_LEVEL,
        "the level after three wins should be {EXPECTED_LEVEL}, it is {}",
        game.level
    );
}

#[test]
fn scene_assert_that_when_player_wins_3_times_then_level_is_changed() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    game.wins = SETTINGS_AT_START.wins_per_level - 1;
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_AI,
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .y,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    let level_before_the_tick = game.level;
    run_update_with_frames(&mut game, &[&[]]);

    let the_level_changed = game.level != level_before_the_tick;

    const EXPECTED_THE_LEVEL_CHANGED: bool = true;
    assert_eq!(
        the_level_changed, EXPECTED_THE_LEVEL_CHANGED,
        "that the level changed from {level_before_the_tick} after three wins should be {EXPECTED_THE_LEVEL_CHANGED}, it is {the_level_changed} at {}",
        game.level
    );
}

#[test]
fn scene_assert_that_when_player_wins_3_times_then_wins_reset_to_0() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    game.wins = SETTINGS_AT_START.wins_per_level - 1;
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_AI,
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .y,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    const EXPECTED_WINS: i32 = 0;
    assert_eq!(
        game.wins, EXPECTED_WINS,
        "the wins after the level rose should be {EXPECTED_WINS}, they are {}",
        game.wins
    );
}

#[test]
fn scene_assert_that_wins_stay_0_when_game_is_lost() {
    let mut game = GameInfo::new(describe_render_configuration());
    game.window_size = game.render_configuration.projection_size;
    game.window_pixel_size = IVec2::ZERO;
    setup_game(&mut game, SETTINGS_AT_START);
    game.level = SETTINGS_AT_START.lowest_level;
    switch_world_to_scene_startup(&mut game.current_scene);
    set_up_a_new_game(
        &mut game.current_scene,
        game.settings.field_width,
        game.settings.field_height,
        game.settings.paddle_width,
        game.settings.paddle_height,
        game.settings.paddle_margin_x,
        game.settings.ball_size,
        game.settings.ball_speed_meters_per_second,
        game.settings.ball_direction_ratio,
        game.settings.wall_thickness,
    );

    let Some(world_state) = read_world_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test starts in the game scene",
    ) else {
        return;
    };

    const CURRENT_SPEED_OF_A_STILL_BALL: i32 = 0;
    world_state.ball = Ball::new(
        ICircle::new(
            IVec2::new(
                CURRENT_BALL_X_BEHIND_THE_PLAYER,
                calculate_position_ball_is_served_at(
                    SETTINGS_AT_START.field_width,
                    SETTINGS_AT_START.field_height,
                )
                .y,
            ),
            calculate_radius_of_ball(SETTINGS_AT_START.ball_size),
        ),
        IVec2::new(0, 0),
        CURRENT_SPEED_OF_A_STILL_BALL,
    );

    run_update_with_frames(&mut game, &[&[]]);

    const EXPECTED_WINS: i32 = 0;
    assert_eq!(
        game.wins, EXPECTED_WINS,
        "the wins after the lost game should be {EXPECTED_WINS}, they are {}",
        game.wins
    );
}

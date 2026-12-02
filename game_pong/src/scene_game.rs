//! The game scene: the paddles, the ball, the levels and the menu of a lost game.

use std::collections::VecDeque;

use fenrir_utils::easing::calculate_ease_in_out_quad_progress;
use fenrir_utils::graphics::{Gpu, NO_TINT_COLOR, upload_to_instance_buffer};
use fenrir_utils::math::{FIXED_POINT_ONE, calculate_center_collider, calculate_distance_per_tick};
use fenrir_utils::physics::{TICKS_PER_SECOND, check_collision_circle_rec};
use fenrir_utils::types::{Camera2D, ICircle, IRect};
use glam::{IVec2, Mat4, Vec2};

use crate::atlas_generated::AtlasSpriteKind;
use crate::atlas_sprites_generated::frame_of_sprite;
use crate::core_debug::DebugInfo;
use crate::core_entities::{Ball, Paddle, PaddleHitKind, WallHitKind};
use crate::core_game_info::{GameInfo, GameStatusKind, ScorerKind};
use crate::core_game_settings::GameSettings;
use crate::core_graphics::{
    Glyph, OldTvPipeline, PreviousTick, Renderer, SpritesPipeline, SurfaceOfWindow, UiPipeline,
    UniformSlotKind, WavePipeline, read_layer_size_of_atlases,
};
use crate::core_input::InputCommand;
use crate::core_rendering::{
    begin_frame, begin_world_pass, calculate_progress_of_collapse, calculate_screen_rect,
    calculate_view_projection, determine_draw_position_between_ticks,
    determine_menu_choice_based_on_scene_game_menu_choice, draw_atlas_sprite_when_visible,
    draw_centered_title, draw_collapsing_frame, draw_menu_items, draw_post_pass,
    draw_quads_of_list, draw_text, draw_ui_pass, end_frame, push_shaders_of_pipeline,
    read_uniform_slot,
};
use crate::core_scenes::{CollapseKind, SceneKind, SceneRequestKind};
use crate::shaders::{
    ShaderOldTvVertex, ShaderSpriteVertex, ShaderSpritesVertex, ShaderWaveVertex,
};
use crate::{SOUND_KIND_COUNT, SoundKind, add_sound_to_play};

/// The ticks the frame of the game scene takes to collapse.
pub(crate) const SCENE_GAME_COLLAPSE_TICKS: i32 = TICKS_PER_SECOND;

/// The state of the game scene.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SceneGameState {
    /// The paddles, the ball, the walls and the events of the tick.
    pub(crate) world_state: SceneGameSimulationState,
    /// How strong the paddle of the player blooms, in fixed point.
    pub(crate) player_bloom: i32,
    /// How strong the paddle of the ai blooms, in fixed point.
    pub(crate) ai_bloom: i32,
    /// How strong the sprites shake, in fixed point.
    pub(crate) shake: i32,
    /// The marked menu item of a lost game.
    pub(crate) menu_choice: SceneGameMenuChoiceKind,
    /// The ticks the frame has collapsed.
    pub(crate) collapse_ticks: i32,
    /// How far the collapse of the frame is.
    pub(crate) collapse: CollapseKind,
    /// Whether the player asked to quit in the last tick.
    pub(crate) quit_requested: bool,
    /// Whether the game is paused after the last tick.
    pub(crate) pause_requested: bool,
}

/// Creates the state of the game scene with a menu item marked.
#[must_use]
pub(crate) fn create_scene_game_state(menu_choice: SceneGameMenuChoiceKind) -> Box<SceneGameState> {
    Box::new(SceneGameState {
        menu_choice,
        ..SceneGameState::default()
    })
}

/// The paddles, the ball, the walls and the events of a tick.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SceneGameSimulationState {
    /// The paddle of the player.
    pub(crate) player_paddle: Paddle,
    /// The paddle of the ai.
    pub(crate) ai_paddle: Paddle,
    /// The ball.
    pub(crate) ball: Ball,
    /// The wall above the field.
    pub(crate) wall_above: IRect,
    /// The wall below the field.
    pub(crate) wall_below: IRect,
    /// The collider behind the player.
    pub(crate) wall_left: IRect,
    /// The collider behind the ai.
    pub(crate) wall_right: IRect,
    /// The events of the last tick.
    pub(crate) events: Vec<SceneGameEvent>,
}

/// The menu items of a lost game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SceneGameMenuChoiceKind {
    /// Start a new game.
    #[default]
    StartGame,
    /// Quit the game.
    QuitGame,
}

/// Every menu item of a lost game, in the order of the enum.
pub(crate) const SCENE_GAME_MENU_CHOICE_KINDS: [SceneGameMenuChoiceKind; 2] = [
    SceneGameMenuChoiceKind::StartGame,
    SceneGameMenuChoiceKind::QuitGame,
];

/// What the game scene asks of the game after a tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SceneGameResult {
    /// The sounds the tick plays.
    pub(crate) sounds_to_play: [bool; SOUND_KIND_COUNT],
    /// The request of the scene.
    pub(crate) request: SceneRequestKind,
}

impl SceneGameResult {
    /// Creates the result of a tick of the game scene.
    #[must_use]
    pub(crate) const fn new(
        sounds_to_play: [bool; SOUND_KIND_COUNT],
        request: SceneRequestKind,
    ) -> Self {
        Self {
            sounds_to_play,
            request,
        }
    }
}

/// What happened in a tick of the game scene.
#[expect(
    clippy::enum_variant_names,
    reason = "the events keep the names of the events of the Odin version"
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SceneGameEvent {
    /// The ball hits the paddle of the ai.
    BallHitsTheAiPaddle,
    /// The ball hits the collider behind the ai.
    BallHitsTheColliderBehindTheAi,
    /// The ball hits the collider behind the player.
    BallHitsTheColliderBehindThePlayer,
    /// The ball hits the paddle of the player.
    BallHitsThePlayerPaddle,
}

/// Returns how far the ball is below the center of a paddle.
#[must_use]
pub(crate) const fn calculate_aim_of_paddle(center_ball: IVec2, irect_paddle: IRect) -> i32 {
    center_ball.y - calculate_center_collider(irect_paddle).y
}

/// Returns where a paddle moves to in a tick, kept inside the field.
#[must_use]
pub(crate) const fn calculate_moved_collider_of_paddle(
    collider: IRect,
    velocity: IVec2,
    field_height: i32,
) -> IRect {
    let mut result = collider;
    result.x += calculate_distance_per_tick(velocity.x);
    result.y = clamp_between(
        result.y + calculate_distance_per_tick(velocity.y),
        0,
        field_height - result.h,
    );

    result
}

/// Returns where the ball is served: the center of the field.
#[must_use]
pub(crate) const fn calculate_position_ball_is_served_at(
    field_width: i32,
    field_height: i32,
) -> IVec2 {
    IVec2::new(field_width / 2, field_height / 2)
}

/// Returns the radius of a ball of a size.
#[must_use]
pub(crate) const fn calculate_radius_of_ball(ball_size: i32) -> i32 {
    ball_size / 2
}

/// Returns the ramp progress of a paddle after a tick and its velocity at that progress: the ramp
/// rises while the paddle keeps its direction and falls when it turns or stops.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "the eased speed is at most the full speed, which is an i32"
)]
pub(crate) const fn calculate_ramp_and_velocity_of_a_paddle(
    velocity: i32,
    ramp_progress: i32,
    direction: i32,
    full_speed: i32,
    ramp_ticks: i32,
) -> (i32, i32) {
    let moving = velocity.signum();
    let progress_per_tick = (FIXED_POINT_ONE + ramp_ticks - 1) / ramp_ticks;
    let mut ramp_progress = ramp_progress;
    let mut direction = direction;

    if direction != 0 && (moving == 0 || moving == direction) {
        ramp_progress = min_of(ramp_progress + progress_per_tick, FIXED_POINT_ONE);
    } else {
        ramp_progress = max_of(ramp_progress - progress_per_tick, 0);
        direction = moving;
    }

    let progress_eased = calculate_ease_in_out_quad_progress(ramp_progress);
    let velocity_ramped = direction
        * ((full_speed as i64) * (progress_eased as i64) / (FIXED_POINT_ONE as i64)) as i32;

    (ramp_progress, velocity_ramped)
}

/// Returns the velocity of a paddle after a tick and its ramp progress. A paddle that follows the
/// ball moves toward it, but not faster than its ramped speed.
#[must_use]
pub(crate) const fn calculate_velocity_and_ramp_progress_of_paddle(
    paddle: Paddle,
    center_ball: IVec2,
    ramp_ticks: i32,
    the_paddle_follows_the_ball: bool,
) -> (IVec2, i32) {
    let (ramp_progress, speed) = calculate_ramp_and_velocity_of_a_paddle(
        paddle.velocity.y,
        paddle.ramp_progress,
        paddle.direction,
        paddle.speed,
        ramp_ticks,
    );
    let velocity_y = if the_paddle_follows_the_ball {
        let aim_of_the_paddle = calculate_aim_of_paddle(center_ball, paddle.collider);
        let speed_of_the_aim = aim_of_the_paddle * TICKS_PER_SECOND;
        clamp_between(speed_of_the_aim, -speed.abs(), speed.abs())
    } else {
        speed
    };

    (IVec2::new(0, velocity_y), ramp_progress)
}

/// Returns the velocity of a ball at a speed in a direction, steeper or flatter by the ratio.
#[must_use]
pub(crate) const fn calculate_velocity_of_ball(
    ball_speed: i32,
    direction: IVec2,
    direction_ratio: IVec2,
) -> IVec2 {
    IVec2::new(
        direction.x * ball_speed,
        direction.y * ball_speed * direction_ratio.y / direction_ratio.x,
    )
}

/// Returns the menu item of a lost game that is marked after a command, and whether it is chosen.
#[must_use]
pub(crate) fn determine_scene_game_menu_mark_based_on_commands(
    command: Option<InputCommand>,
    menu_choice_pointed: Option<SceneGameMenuChoiceKind>,
    index_carried: usize,
    chosen_carried: bool,
    collapse: CollapseKind,
) -> (usize, bool) {
    if collapse == CollapseKind::Running || chosen_carried {
        return (index_carried, chosen_carried);
    }

    let item_count = SCENE_GAME_MENU_CHOICE_KINDS.len();
    let mut index_carried = index_carried;
    if command == Some(InputCommand::KeySelectUp) {
        index_carried = (index_carried + item_count - 1) % item_count;
    } else if command == Some(InputCommand::KeySelectDown) {
        index_carried = (index_carried + 1) % item_count;
    }

    if let Some(menu_choice) = menu_choice_pointed {
        index_carried = menu_choice as usize;
    }

    if command == Some(InputCommand::SceneGameStartGameSelected) {
        index_carried = SceneGameMenuChoiceKind::StartGame as usize;
    } else if command == Some(InputCommand::SceneGameQuitGameSelected) {
        index_carried = SceneGameMenuChoiceKind::QuitGame as usize;
    }

    let mark_of_the_menu = matches!(
        command,
        Some(
            InputCommand::KeyChoose
                | InputCommand::SceneGameStartGameSelected
                | InputCommand::SceneGameQuitGameSelected
        )
    );

    (index_carried, mark_of_the_menu)
}

/// Moves the paddles and the ball for a tick, bounces the ball off the walls and the paddles,
/// and records the events of the tick.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
#[expect(
    clippy::too_many_lines,
    reason = "a tick moves the paddles and the ball in one place, as the Odin procedure does"
)]
pub(crate) fn move_paddles_and_ball(
    world_state: &mut SceneGameSimulationState,
    direction_of_the_player: i32,
    scorer: ScorerKind,
    goals_ai: i32,
    goals_player: i32,
    paddle_ramp_ticks: i32,
    ball_direction_ratio: IVec2,
    field_height: i32,
) {
    let center_ball = world_state.ball.collider.center;
    world_state.player_paddle.direction = direction_of_the_player;
    world_state.ai_paddle.direction =
        calculate_aim_of_paddle(center_ball, world_state.ai_paddle.collider).signum();

    (
        world_state.player_paddle.velocity_new,
        world_state.player_paddle.ramp_progress_new,
    ) = calculate_velocity_and_ramp_progress_of_paddle(
        world_state.player_paddle,
        center_ball,
        paddle_ramp_ticks,
        false,
    );
    (
        world_state.ai_paddle.velocity_new,
        world_state.ai_paddle.ramp_progress_new,
    ) = calculate_velocity_and_ramp_progress_of_paddle(
        world_state.ai_paddle,
        center_ball,
        paddle_ramp_ticks,
        true,
    );

    let ball = &mut world_state.ball;
    let mut direction_of_the_ball = IVec2::new(1, 1);
    if ball.velocity.x < 0 {
        direction_of_the_ball.x = -1;
    }

    if ball.velocity.y < 0 {
        direction_of_the_ball.y = -1;
    }

    if scorer != ScorerKind::None {
        direction_of_the_ball.x = 1;
        if (goals_ai + goals_player) % 2 == 1 {
            direction_of_the_ball.x = -1;
        }

        direction_of_the_ball.y = 1;
    }

    ball.velocity_new = calculate_velocity_of_ball(
        ball.current_speed,
        direction_of_the_ball,
        ball_direction_ratio,
    );

    world_state.player_paddle.collider_moved = calculate_moved_collider_of_paddle(
        world_state.player_paddle.collider,
        world_state.player_paddle.velocity_new,
        field_height,
    );
    world_state.ai_paddle.collider_moved = calculate_moved_collider_of_paddle(
        world_state.ai_paddle.collider,
        world_state.ai_paddle.velocity_new,
        field_height,
    );

    let ball = &mut world_state.ball;
    ball.collider_moved = ball.collider;
    ball.collider_moved.center += IVec2::new(
        calculate_distance_per_tick(ball.velocity_new.x),
        calculate_distance_per_tick(ball.velocity_new.y),
    );

    ball.paddle_hit = PaddleHitKind::None;
    if check_collision_circle_rec(
        ball.collider_moved,
        world_state.player_paddle.collider_moved,
    ) {
        ball.paddle_hit = PaddleHitKind::Player;
    } else if check_collision_circle_rec(ball.collider_moved, world_state.ai_paddle.collider_moved)
    {
        ball.paddle_hit = PaddleHitKind::Ai;
    }

    ball.wall_hit = WallHitKind::None;
    if check_collision_circle_rec(ball.collider_moved, world_state.wall_above) {
        ball.wall_hit = WallHitKind::Above;
    } else if check_collision_circle_rec(ball.collider_moved, world_state.wall_below) {
        ball.wall_hit = WallHitKind::Below;
    }

    if check_collision_circle_rec(ball.collider_moved, world_state.wall_left) {
        world_state
            .events
            .push(SceneGameEvent::BallHitsTheColliderBehindThePlayer);
    } else if check_collision_circle_rec(ball.collider_moved, world_state.wall_right) {
        world_state
            .events
            .push(SceneGameEvent::BallHitsTheColliderBehindTheAi);
    }

    match ball.paddle_hit {
        PaddleHitKind::None => {}
        PaddleHitKind::Player => world_state
            .events
            .push(SceneGameEvent::BallHitsThePlayerPaddle),
        PaddleHitKind::Ai => world_state.events.push(SceneGameEvent::BallHitsTheAiPaddle),
    }

    ball.velocity_bounced = ball.velocity_new;
    match ball.wall_hit {
        WallHitKind::None => {}
        WallHitKind::Above => ball.velocity_bounced.y = ball.velocity_bounced.y.abs(),
        WallHitKind::Below => ball.velocity_bounced.y = -ball.velocity_bounced.y.abs(),
    }

    match ball.paddle_hit {
        PaddleHitKind::None => {}
        PaddleHitKind::Player => ball.velocity_bounced.x = ball.velocity_bounced.x.abs(),
        PaddleHitKind::Ai => ball.velocity_bounced.x = -ball.velocity_bounced.x.abs(),
    }

    let player_paddle = &mut world_state.player_paddle;
    player_paddle.collider = player_paddle.collider_moved;
    player_paddle.velocity = player_paddle.velocity_new;
    player_paddle.ramp_progress = player_paddle.ramp_progress_new;
    let ai_paddle = &mut world_state.ai_paddle;
    ai_paddle.collider = ai_paddle.collider_moved;
    ai_paddle.velocity = ai_paddle.velocity_new;
    ai_paddle.ramp_progress = ai_paddle.ramp_progress_new;

    ball.collider = ball.collider_moved;
    ball.velocity = ball.velocity_bounced;
}

/// Runs a tick of the menu of a lost game: marks and chooses menu items and collapses the frame
/// after start game is chosen.
///
/// Returns whether quit game is chosen or the player asked to quit.
#[must_use]
pub(crate) fn process_menu_of_lost_game(
    menu_choice: &mut SceneGameMenuChoiceKind,
    collapse_ticks: &mut i32,
    collapse: &mut CollapseKind,
    commands: &VecDeque<InputCommand>,
) -> bool {
    let mut menu_choice_pointed = None;
    for command in commands {
        if *command == InputCommand::SceneGameStartGamePointed {
            menu_choice_pointed = Some(SceneGameMenuChoiceKind::StartGame);
        } else if *command == InputCommand::SceneGameQuitGamePointed {
            menu_choice_pointed = Some(SceneGameMenuChoiceKind::QuitGame);
        }
    }

    let (mut index_of_the_marked_choice, mut chosen) =
        determine_scene_game_menu_mark_based_on_commands(
            None,
            menu_choice_pointed,
            *menu_choice as usize,
            false,
            *collapse,
        );

    let mut quit_requested = false;
    for command in commands {
        if quit_requested {
            break;
        }

        if *command == InputCommand::QuitRequested {
            quit_requested = true;
        } else if matches!(
            command,
            InputCommand::KeySelectUp
                | InputCommand::KeySelectDown
                | InputCommand::KeyChoose
                | InputCommand::SceneGameStartGameSelected
                | InputCommand::SceneGameQuitGameSelected
        ) {
            (index_of_the_marked_choice, chosen) = determine_scene_game_menu_mark_based_on_commands(
                Some(*command),
                menu_choice_pointed,
                index_of_the_marked_choice,
                chosen,
                *collapse,
            );
        }
    }

    if quit_requested {
        if *collapse == CollapseKind::Ended {
            *collapse = CollapseKind::None;
        }

        return true;
    }

    let start_chosen =
        chosen && index_of_the_marked_choice == SceneGameMenuChoiceKind::StartGame as usize;
    let result = chosen && index_of_the_marked_choice == SceneGameMenuChoiceKind::QuitGame as usize;

    *menu_choice = SCENE_GAME_MENU_CHOICE_KINDS
        .get(index_of_the_marked_choice)
        .copied()
        .unwrap_or_default();

    if *collapse == CollapseKind::Running {
        let collapse_ticks_advanced = *collapse_ticks + 1;
        if collapse_ticks_advanced >= SCENE_GAME_COLLAPSE_TICKS {
            (*collapse_ticks, *collapse) = (SCENE_GAME_COLLAPSE_TICKS, CollapseKind::Ended);
        } else {
            (*collapse_ticks, *collapse) = (collapse_ticks_advanced, CollapseKind::Running);
        }
    } else if start_chosen {
        (*collapse_ticks, *collapse) = (0, CollapseKind::Running);
    } else {
        (*collapse_ticks, *collapse) = (0, CollapseKind::None);
    }

    result
}

/// Gives the paddles and the ball the speeds and the sizes of a level.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn reset_ball_and_paddles_to_level(
    player_paddle_speed: &mut i32,
    player_paddle_height: &mut i32,
    ai_paddle_speed: &mut i32,
    ai_paddle_height: &mut i32,
    ball_speed: &mut i32,
    ball_radius: &mut i32,
    level: i32,
    paddle_speed_meters_per_second: i32,
    paddle_height: i32,
    ai_speed_at_the_start_meters_per_second: i32,
    ai_speed_rise_per_level_meters_per_second: i32,
    ai_speed_max_meters_per_second: i32,
    ball_speed_meters_per_second: i32,
    ball_size: i32,
) {
    *player_paddle_speed = paddle_speed_meters_per_second;
    *player_paddle_height = paddle_height;
    *ai_paddle_speed = (ai_speed_at_the_start_meters_per_second
        + ai_speed_rise_per_level_meters_per_second * (level - 1))
        .min(ai_speed_max_meters_per_second);
    *ai_paddle_height = paddle_height;
    *ball_speed = ball_speed_meters_per_second;
    *ball_radius = calculate_radius_of_ball(ball_size);
}

/// Adds the paddles, the ball, the level line, the menu of a lost game and the collapsing frame of
/// the game scene to the lists of the renderer.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
#[expect(
    clippy::too_many_lines,
    reason = "the scene is drawn in one place, as the Odin procedure does"
)]
pub(crate) fn scene_game_draw(
    renderer: &mut Renderer,
    scene_state: &SceneGameState,
    previous_tick: Option<PreviousTick>,
    alpha: f32,
    level: i32,
    wins: i32,
    wins_per_level: i32,
    status: GameStatusKind,
    camera: Camera2D,
    projection_size: IVec2,
    menu_texts: &[&'static str; 2],
    menu_title_y: f32,
    menu_item_spacing: f32,
    line_height: f32,
    glyphs_text: &[Glyph],
) {
    renderer.world.sprites_pipeline.vertex_shader.shake_strength =
        convert_fixed_point_to_share(scene_state.shake);
    renderer.world.sprites_pipeline.vertex_shader.bloom_strength =
        convert_fixed_point_to_share(scene_state.player_bloom.max(scene_state.ai_bloom));

    let layer_size = read_layer_size_of_atlases(renderer.atlases.as_ref());
    let screen_rect_world = calculate_screen_rect(camera, projection_size);
    let world_state = &scene_state.world_state;
    let tick_previous = previous_tick.unwrap_or_default();
    let previous_tick_valid = previous_tick.is_some();
    let sprite_paddle = frame_of_sprite(AtlasSpriteKind::Paddle0);
    let sprite_ball = frame_of_sprite(AtlasSpriteKind::Ball0);

    let instances_player_paddle = if scene_state.player_bloom > 0 {
        &mut renderer.world.sprites_bloomed
    } else {
        &mut renderer.world.sprites
    };
    draw_atlas_sprite_when_visible(
        instances_player_paddle,
        sprite_paddle,
        determine_draw_position_between_ticks(
            IVec2::new(
                world_state.player_paddle.collider.x,
                world_state.player_paddle.collider.y,
            ),
            tick_previous.player_paddle_position,
            previous_tick_valid,
            world_state.player_paddle.speed,
            alpha,
        ),
        NO_TINT_COLOR,
        screen_rect_world,
        layer_size,
    );

    let instances_ai_paddle = if scene_state.ai_bloom > 0 {
        &mut renderer.world.sprites_bloomed
    } else if scene_state.shake > 0 {
        &mut renderer.world.sprites
    } else {
        &mut renderer.world.waves
    };
    draw_atlas_sprite_when_visible(
        instances_ai_paddle,
        sprite_paddle,
        determine_draw_position_between_ticks(
            IVec2::new(
                world_state.ai_paddle.collider.x,
                world_state.ai_paddle.collider.y,
            ),
            tick_previous.ai_paddle_position,
            previous_tick_valid,
            world_state.ai_paddle.speed,
            alpha,
        ),
        renderer.world.ai_paddle_color,
        screen_rect_world,
        layer_size,
    );

    draw_atlas_sprite_when_visible(
        &mut renderer.world.sprites,
        sprite_ball,
        determine_draw_position_between_ticks(
            world_state.ball.collider.center - world_state.ball.collider.radius,
            tick_previous.ball_position,
            previous_tick_valid,
            world_state.ball.current_speed,
            alpha,
        ),
        NO_TINT_COLOR,
        screen_rect_world,
        layer_size,
    );

    draw_text(
        &mut renderer.ui.glyphs,
        glyphs_text,
        &format_numbers_into_text(
            renderer.ui.level_line_format,
            &[level, wins, wins_per_level],
        ),
        Vec2::new(renderer.ui.level_line_margin, renderer.ui.level_line_margin),
        NO_TINT_COLOR,
        layer_size,
    );

    if status == GameStatusKind::Lost {
        draw_centered_title(
            &mut renderer.ui.glyphs,
            renderer.ui.lost_game_text,
            layer_size,
            renderer.ui.title_color,
            menu_title_y,
            line_height,
            projection_size,
            glyphs_text,
        );
        draw_menu_items(
            &mut renderer.ui.glyphs,
            &mut renderer.world.waves,
            layer_size,
            determine_menu_choice_based_on_scene_game_menu_choice(scene_state.menu_choice),
            menu_texts,
            renderer.world.menu_marked_color,
            renderer.ui.menu_unmarked_color,
            menu_title_y,
            menu_item_spacing,
            line_height,
            projection_size,
            glyphs_text,
        );
    }

    draw_collapsing_frame(
        &mut renderer.post.frames,
        calculate_progress_of_collapse(
            scene_state.collapse_ticks,
            tick_previous.collapse_ticks,
            previous_tick_valid,
            SCENE_GAME_COLLAPSE_TICKS,
            alpha,
        ),
        renderer.frame_size,
        renderer.post.width_collapse_start,
        projection_size,
    );
}

/// Draws the lists of the game scene into the frame textures: the shaking, blooming and waving
/// sprites, the text and the old tv look.
#[expect(
    clippy::too_many_lines,
    reason = "the frame is drawn in one place, as the Odin procedure does"
)]
pub(crate) fn scene_game_render_frame(
    renderer: &mut Renderer,
    gpu_device: Option<&Gpu>,
    surface: Option<&SurfaceOfWindow>,
    projection: Mat4,
    camera: Camera2D,
    seconds: f32,
    debug_info: &mut DebugInfo,
) {
    let Some(gpu_device) = gpu_device else {
        return;
    };
    let Some(mut frame_targets) = begin_frame(
        gpu_device,
        surface,
        renderer.world.target.as_ref(),
        renderer.output_texture.as_ref(),
        renderer.frame_size,
    ) else {
        return;
    };

    let world_sprites_uploaded = upload_to_instance_buffer(
        gpu_device,
        &mut renderer.world.sprites_buffer,
        bytemuck::cast_slice(&renderer.world.sprites),
    );
    let world_sprites_bloomed_uploaded = upload_to_instance_buffer(
        gpu_device,
        &mut renderer.world.sprites_bloomed_buffer,
        bytemuck::cast_slice(&renderer.world.sprites_bloomed),
    );
    let world_waves_uploaded = upload_to_instance_buffer(
        gpu_device,
        &mut renderer.world.waves_buffer,
        bytemuck::cast_slice(&renderer.world.waves),
    );
    let ui_glyphs_uploaded = upload_to_instance_buffer(
        gpu_device,
        &mut renderer.ui.glyphs_buffer,
        bytemuck::cast_slice(&renderer.ui.glyphs),
    );
    let post_frames_uploaded = upload_to_instance_buffer(
        gpu_device,
        &mut renderer.post.frames_buffer,
        bytemuck::cast_slice(&renderer.post.frames),
    );

    let view_projection = calculate_view_projection(camera, projection);

    renderer.world.sprites_pipeline = SpritesPipeline {
        vertex_shader: ShaderSpritesVertex::new(
            view_projection,
            seconds,
            renderer.world.sprites_pipeline.vertex_shader.shake_strength,
            renderer.world.sprites_pipeline.vertex_shader.bloom_strength,
        ),
    };
    renderer.world.wave_pipeline = WavePipeline {
        vertex_shader: ShaderWaveVertex::new(view_projection, seconds),
    };
    if let (Some(world_target), Some(bindings)) = (&renderer.world.target, &renderer.bindings)
        && let Some(atlas_binding) = &bindings.atlas_bind_group
    {
        let mut world_pass = begin_world_pass(
            &mut frame_targets.command_buffer,
            world_target,
            renderer.world.frame_clear_color,
        );

        if world_sprites_uploaded && !renderer.world.sprites.is_empty() {
            let mut sprites_pipeline_without_bloom = renderer.world.sprites_pipeline;
            sprites_pipeline_without_bloom.vertex_shader.bloom_strength = 0.0;
            let uniform_slot = read_uniform_slot(bindings, UniformSlotKind::Sprites);
            push_shaders_of_pipeline(
                &gpu_device.queue,
                uniform_slot,
                bytemuck::bytes_of(&sprites_pipeline_without_bloom.vertex_shader),
            );
            draw_quads_of_list(
                &mut world_pass,
                renderer.quad_geometry.as_ref(),
                renderer.world.sprites_render_pipeline.as_ref(),
                atlas_binding,
                uniform_slot,
                renderer.world.sprites_buffer.buffer.as_ref(),
                renderer.world.sprites.len(),
            );
        }

        if world_sprites_bloomed_uploaded && !renderer.world.sprites_bloomed.is_empty() {
            let uniform_slot = read_uniform_slot(bindings, UniformSlotKind::SpritesBloomed);
            push_shaders_of_pipeline(
                &gpu_device.queue,
                uniform_slot,
                bytemuck::bytes_of(&renderer.world.sprites_pipeline.vertex_shader),
            );
            draw_quads_of_list(
                &mut world_pass,
                renderer.quad_geometry.as_ref(),
                renderer.world.sprites_render_pipeline.as_ref(),
                atlas_binding,
                uniform_slot,
                renderer.world.sprites_bloomed_buffer.buffer.as_ref(),
                renderer.world.sprites_bloomed.len(),
            );
        }

        let uniform_slot = read_uniform_slot(bindings, UniformSlotKind::Waves);
        push_shaders_of_pipeline(
            &gpu_device.queue,
            uniform_slot,
            bytemuck::bytes_of(&renderer.world.wave_pipeline.vertex_shader),
        );

        if world_waves_uploaded && !renderer.world.waves.is_empty() {
            draw_quads_of_list(
                &mut world_pass,
                renderer.quad_geometry.as_ref(),
                renderer.world.wave_render_pipeline.as_ref(),
                atlas_binding,
                uniform_slot,
                renderer.world.waves_buffer.buffer.as_ref(),
                renderer.world.waves.len(),
            );
        }
    }

    renderer.ui.pipeline = UiPipeline {
        vertex_shader: ShaderSpriteVertex::new(view_projection),
    };
    draw_ui_pass(
        &mut frame_targets.command_buffer,
        renderer,
        ui_glyphs_uploaded,
        gpu_device,
    );

    renderer.post.pipeline = OldTvPipeline {
        vertex_shader: ShaderOldTvVertex::new(
            calculate_view_projection(Camera2D::new(IVec2::new(0, 0), 1.0), projection),
            seconds,
        ),
    };
    draw_post_pass(
        &mut frame_targets,
        &renderer.post,
        renderer.quad_geometry.as_ref(),
        renderer.world.target.as_ref(),
        renderer.sampler.as_ref(),
        post_frames_uploaded,
        gpu_device,
        renderer.bindings.as_ref(),
    );
    end_frame(frame_targets, gpu_device, surface, debug_info);
}

/// Runs a tick of the game scene: moves the paddles and the ball, counts the goals, the wins and
/// the levels, fades the bloom and the shake, and runs the menu of a lost game.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "a tick of the scene runs in one place, as the Odin version did"
)]
pub(crate) fn scene_game_update(
    scene_state: &mut SceneGameState,
    commands: &VecDeque<InputCommand>,
    game: &mut GameInfo<'_>,
    game_settings: &GameSettings,
) -> SceneGameResult {
    let mut result = SceneGameResult::new([false; SOUND_KIND_COUNT], SceneRequestKind::None);

    if game.status == GameStatusKind::Lost {
        let quit_chosen = process_menu_of_lost_game(
            &mut scene_state.menu_choice,
            &mut scene_state.collapse_ticks,
            &mut scene_state.collapse,
            commands,
        );
        if quit_chosen {
            result.request = SceneRequestKind::Quit;
        } else if scene_state.collapse == CollapseKind::Ended {
            result.request = SceneRequestKind::NewGame;
        }

        return result;
    }

    scene_state.world_state.events.clear();
    scene_state.quit_requested = false;
    scene_state.pause_requested = game.status == GameStatusKind::Paused;

    let mut direction_of_the_player: i32 = 0;
    for command in commands {
        if scene_state.quit_requested {
            break;
        }

        if *command == InputCommand::QuitRequested {
            scene_state.quit_requested = true;
        } else if *command == InputCommand::RequestPauseOnOff {
            scene_state.pause_requested = !scene_state.pause_requested;
        } else if *command == InputCommand::KeyMoveUp {
            direction_of_the_player = (direction_of_the_player - 1).max(-1);
        } else if *command == InputCommand::KeyMoveDown {
            direction_of_the_player = (direction_of_the_player + 1).min(1);
        }
    }

    if !scene_state.quit_requested && !scene_state.pause_requested {
        move_paddles_and_ball(
            &mut scene_state.world_state,
            direction_of_the_player,
            game.scorer,
            game.goals_ai,
            game.goals_player,
            game_settings.paddle_ramp_ticks,
            game_settings.ball_direction_ratio,
            game_settings.field_height,
        );
    }

    if scene_state.quit_requested {
        result.request = SceneRequestKind::Quit;
    }

    game.status = GameStatusKind::Playing;
    if scene_state.pause_requested {
        game.status = GameStatusKind::Paused;
    }

    if scene_state.quit_requested || scene_state.pause_requested {
        return result;
    }

    let world_state = &mut scene_state.world_state;
    let mut goals_ai = game.goals_ai;
    let mut goals_player = game.goals_player;
    let mut scorer = ScorerKind::None;
    let mut paddle_hit = PaddleHitKind::None;
    for event in &world_state.events {
        match event {
            SceneGameEvent::BallHitsThePlayerPaddle => {
                add_sound_to_play(&mut result.sounds_to_play, SoundKind::PaddleHitPlayer);
                paddle_hit = PaddleHitKind::Player;
            }
            SceneGameEvent::BallHitsTheAiPaddle => {
                add_sound_to_play(&mut result.sounds_to_play, SoundKind::PaddleHitAi);
                paddle_hit = PaddleHitKind::Ai;
            }
            SceneGameEvent::BallHitsTheColliderBehindThePlayer => {
                world_state.ball.collider.center = calculate_position_ball_is_served_at(
                    game_settings.field_width,
                    game_settings.field_height,
                );
                goals_ai += 1;
                scorer = ScorerKind::Ai;
            }
            SceneGameEvent::BallHitsTheColliderBehindTheAi => {
                world_state.ball.collider.center = calculate_position_ball_is_served_at(
                    game_settings.field_width,
                    game_settings.field_height,
                );
                goals_player += 1;
                scorer = ScorerKind::Player;
            }
        }
    }

    game.goals_ai = goals_ai;
    game.goals_player = goals_player;
    game.scorer = scorer;

    let mut player_bloom = scene_state.player_bloom;
    let mut ai_bloom = scene_state.ai_bloom;
    let mut shake = scene_state.shake;
    match paddle_hit {
        PaddleHitKind::None => {}
        PaddleHitKind::Player => {
            player_bloom = FIXED_POINT_ONE;
            shake = FIXED_POINT_ONE;
        }
        PaddleHitKind::Ai => ai_bloom = FIXED_POINT_ONE,
    }

    let bloom_decay = game_settings.bloom_fade_per_second / TICKS_PER_SECOND;
    scene_state.player_bloom = (player_bloom - bloom_decay).max(0);
    scene_state.ai_bloom = (ai_bloom - bloom_decay).max(0);
    scene_state.shake = (shake - game_settings.shake_fade_per_second / TICKS_PER_SECOND).max(0);

    let level_carried = game.level;
    let mut level = level_carried;
    let mut wins = game.wins;
    match game.scorer {
        ScorerKind::None => {}
        ScorerKind::Player => {
            wins += 1;
            if wins >= game_settings.wins_per_level {
                level += 1;
                wins = 0;
            }
        }
        ScorerKind::Ai => {
            level -= 1;
            wins = 0;
        }
    }

    game.level = level;
    game.wins = wins;
    if level < game_settings.lowest_level {
        game.status = GameStatusKind::Lost;
    }
    let level_changed = level != level_carried;

    if level_changed {
        let world_state = &mut scene_state.world_state;
        reset_ball_and_paddles_to_level(
            &mut world_state.player_paddle.speed,
            &mut world_state.player_paddle.collider.h,
            &mut world_state.ai_paddle.speed,
            &mut world_state.ai_paddle.collider.h,
            &mut world_state.ball.current_speed,
            &mut world_state.ball.collider.radius,
            game.level,
            game_settings.paddle_speed_meters_per_second,
            game_settings.paddle_height,
            game_settings.ai_speed_at_the_start_meters_per_second,
            game_settings.ai_speed_rise_per_level_meters_per_second,
            game_settings.ai_speed_max_meters_per_second,
            game_settings.ball_speed_meters_per_second,
            game_settings.ball_size,
        );
    }

    result
}

/// Switches the scene to a new game scene with the paddles, the ball and the walls at their start.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn set_up_a_new_game(
    scene_kind: &mut Option<SceneKind>,
    field_width: i32,
    field_height: i32,
    paddle_width: i32,
    paddle_height: i32,
    paddle_margin_x: i32,
    ball_size: i32,
    ball_speed_meters_per_second: i32,
    ball_direction_ratio: IVec2,
    wall_thickness: i32,
) {
    let mut scene_state = create_scene_game_state(SceneGameMenuChoiceKind::StartGame);

    set_up_world_new_game(
        &mut scene_state.world_state,
        field_width,
        field_height,
        paddle_width,
        paddle_height,
        paddle_margin_x,
        ball_size,
        ball_speed_meters_per_second,
        ball_direction_ratio,
        wall_thickness,
    );

    *scene_kind = Some(SceneKind::Game(scene_state));
}

/// Places the paddles and the ball at their start and builds the walls around the field.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn set_up_world_new_game(
    world_state: &mut SceneGameSimulationState,
    field_width: i32,
    field_height: i32,
    paddle_width: i32,
    paddle_height: i32,
    paddle_margin_x: i32,
    ball_size: i32,
    ball_speed_meters_per_second: i32,
    ball_direction_ratio: IVec2,
    wall_thickness: i32,
) {
    let paddle_start_y = (field_height - paddle_height) / 2;

    world_state.player_paddle = Paddle::new(
        IRect::new(paddle_margin_x, paddle_start_y, paddle_width, paddle_height),
        IVec2::new(0, 0),
        0,
        0,
    );
    world_state.ai_paddle = Paddle::new(
        IRect::new(
            field_width - paddle_margin_x - paddle_width,
            paddle_start_y,
            paddle_width,
            paddle_height,
        ),
        IVec2::new(0, 0),
        0,
        0,
    );

    let icircle_ball = ICircle::new(
        calculate_position_ball_is_served_at(field_width, field_height),
        calculate_radius_of_ball(ball_size),
    );

    let velocity_of_the_ball = calculate_velocity_of_ball(
        ball_speed_meters_per_second,
        IVec2::new(1, 1),
        ball_direction_ratio,
    );
    world_state.ball = Ball::new(icircle_ball, velocity_of_the_ball, 0);

    let span_x = field_width + 2 * (ball_size + wall_thickness);
    let span_y = field_height + 2 * wall_thickness;
    let thickness = wall_thickness;
    let outside_x = -(ball_size + wall_thickness);

    world_state.wall_above = IRect::new(outside_x, -thickness, span_x, thickness);
    world_state.wall_below = IRect::new(outside_x, field_height, span_x, thickness);
    world_state.wall_left = IRect::new(outside_x, -thickness, thickness, span_y);
    world_state.wall_right = IRect::new(field_width + ball_size, -thickness, thickness, span_y);
}

/// Starts a new game from the first level: the progress starts over and the game scene starts.
pub(crate) fn start_a_new_game_from_first_level(game: &mut GameInfo<'_>) {
    game.goals_ai = 0;
    game.goals_player = 0;
    game.scorer = ScorerKind::None;
    game.level = game.settings.level_at_start;
    game.wins = 0;
    game.status = GameStatusKind::Playing;

    let settings = game.settings;
    set_up_a_new_game(
        &mut game.current_scene,
        settings.field_width,
        settings.field_height,
        settings.paddle_width,
        settings.paddle_height,
        settings.paddle_margin_x,
        settings.ball_size,
        settings.ball_speed_meters_per_second,
        settings.ball_direction_ratio,
        settings.wall_thickness,
    );
    let Some(SceneKind::Game(scene_state)) = &mut game.current_scene else {
        return;
    };

    let world_state = &mut scene_state.world_state;
    reset_ball_and_paddles_to_level(
        &mut world_state.player_paddle.speed,
        &mut world_state.player_paddle.collider.h,
        &mut world_state.ai_paddle.speed,
        &mut world_state.ai_paddle.collider.h,
        &mut world_state.ball.current_speed,
        &mut world_state.ball.collider.radius,
        settings.level_at_start,
        settings.paddle_speed_meters_per_second,
        settings.paddle_height,
        settings.ai_speed_at_the_start_meters_per_second,
        settings.ai_speed_rise_per_level_meters_per_second,
        settings.ai_speed_max_meters_per_second,
        settings.ball_speed_meters_per_second,
        settings.ball_size,
    );
}

/// Returns a text of a format whose every `%d` is replaced by the next number, as the Odin
/// version formats the level line.
#[must_use]
pub(crate) fn format_numbers_into_text(format: &str, numbers: &[i32]) -> String {
    let mut parts = format.split("%d");
    let mut result = parts.next().unwrap_or_default().to_owned();
    for (part, number) in parts.zip(
        numbers
            .iter()
            .map(ToString::to_string)
            .chain(std::iter::repeat_with(String::new)),
    ) {
        result.push_str(&number);
        result.push_str(part);
    }

    result
}

/// Returns a fixed point share as a share in floating point, where `FIXED_POINT_ONE` is 1.0.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "a fixed point share is at most one, far below the size where f32 loses it"
)]
fn convert_fixed_point_to_share(fixed_point: i32) -> f32 {
    fixed_point as f32 / FIXED_POINT_ONE as f32
}

/// Returns a value clamped between a minimum and a maximum.
#[must_use]
const fn clamp_between(value: i32, minimum: i32, maximum: i32) -> i32 {
    min_of(max_of(value, minimum), maximum)
}

/// Returns the larger of two values.
#[must_use]
const fn max_of(left: i32, right: i32) -> i32 {
    if left > right { left } else { right }
}

/// Returns the smaller of two values.
#[must_use]
const fn min_of(left: i32, right: i32) -> i32 {
    if left < right { left } else { right }
}

#[cfg(test)]
#[path = "scene_game_integration_tests.rs"]
mod integration_tests;

#[cfg(test)]
#[path = "scene_game_scene_tests.rs"]
mod scene_tests;

use fenrir_utils::graphics::{FRAME_FORMAT, Gpu, SpriteInstance};
use fenrir_utils::math::{FIXED_POINT_ONE, METER};
use fenrir_utils::test_helpers::{create_gpu_of_the_test, download_texture_into_a_snapshot};
use fenrir_utils::types::{FRect, ICircle, IRect};
use glam::{IVec2, Vec2};

use super::{SceneGameMenuChoiceKind, create_scene_game_state};
use crate::atlas_generated::AtlasSpriteKind;
use crate::atlas_sprites_generated::frame_of_sprite;
use crate::core_entities::{Ball, Paddle};
use crate::core_game_info::GameInfo;
use crate::core_game_info::GameStatusKind;
use crate::core_game_settings::convert_meters_to_world_units as meters;
use crate::core_graphics::PreviousTick;
use crate::core_rendering::{
    ATLAS_INDEX, FONT_PAGE_INDEX, GraphicsKind, describe_render_configuration,
    determine_draw_position_based_on_world_position,
};
use crate::core_scenes::SceneKind;
use crate::test_helper::{
    TITLE_LOG_OF_THE_TESTS, calculate_place_on_screen_of_instance, count_sprites_of_atlas_layer,
    count_sprites_of_atlas_sprite, expect_that_every_sprite_of_scene_reached_pixels,
    is_every_sprite_inside_window, is_rect_different_between_snapshots,
    read_scene_state_in_game_scene,
};
use crate::{draw, try_initialize};

/// The world of the game scene a test draws.
#[derive(Clone, Copy, Debug)]
enum WorldOfTestKind {
    /// A game with the ball right of the view of the camera of the game and the player paddle
    /// blooming.
    BallRightOfTheView,
    /// A lost game with the ball low on the field and the player paddle blooming.
    LostWithBloomingPlayerPaddle,
    /// A lost game with the ball low on the field and no bloom.
    LostWithoutBloom,
}

/// Sets the game of a test up on the GPU of the test with the world of the game scene of the
/// kind, and draws it.
#[must_use]
fn draw_world_of_game_scene_of_test(
    gpu_of_the_test: Option<&Gpu>,
    world_of_test: WorldOfTestKind,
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

    game.current_scene = Some(SceneKind::Game(create_scene_game_state(
        SceneGameMenuChoiceKind::StartGame,
    )));
    let scene_state = read_scene_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test is created in the game scene",
    )?;

    const CURRENT_PADDLE_SIZE: IVec2 = IVec2::new(meters(0.32), 2 * METER);
    const CURRENT_PADDLE_Y: i32 = 4 * METER;
    scene_state.world_state.player_paddle = Paddle::new(
        IRect::new(
            meters(0.6),
            CURRENT_PADDLE_Y,
            CURRENT_PADDLE_SIZE.x,
            CURRENT_PADDLE_SIZE.y,
        ),
        IVec2::new(0, 0),
        6 * METER,
        0,
    );
    scene_state.world_state.ai_paddle = Paddle::new(
        IRect::new(
            meters(18.28),
            CURRENT_PADDLE_Y,
            CURRENT_PADDLE_SIZE.x,
            CURRENT_PADDLE_SIZE.y,
        ),
        IVec2::new(0, 0),
        meters(2.5),
        0,
    );
    scene_state.world_state.ball = Ball::new(
        ICircle::new(IVec2::new(meters(9.6), meters(5.4)), meters(0.16)),
        IVec2::new(0, 0),
        5 * METER,
    );

    match world_of_test {
        WorldOfTestKind::BallRightOfTheView => {
            const CURRENT_BALL_RIGHT_OF_THE_VIEW: IVec2 = IVec2::new(25 * METER, 9 * METER);
            scene_state.world_state.ball.collider.center = CURRENT_BALL_RIGHT_OF_THE_VIEW;
        }
        WorldOfTestKind::LostWithBloomingPlayerPaddle | WorldOfTestKind::LostWithoutBloom => {
            const CURRENT_BALL_Y: i32 = 9 * METER;
            scene_state.world_state.ball.collider.center.y = CURRENT_BALL_Y;
        }
    }
    scene_state.world_state.wall_above = IRect::new(-METER, -METER, meters(21.2), METER);
    scene_state.world_state.wall_below = IRect::new(-METER, meters(10.8), meters(21.2), METER);
    scene_state.world_state.wall_left = IRect::new(-METER, 0, METER, meters(10.8));
    scene_state.world_state.wall_right = IRect::new(meters(19.2), 0, METER, meters(10.8));

    const CURRENT_SHAKE: i32 = 0;
    scene_state.shake = CURRENT_SHAKE;

    const CURRENT_PLAYER_BLOOM_FULL: i32 = FIXED_POINT_ONE;
    const CURRENT_PLAYER_BLOOM_NONE: i32 = 0;
    scene_state.player_bloom = match world_of_test {
        WorldOfTestKind::BallRightOfTheView | WorldOfTestKind::LostWithBloomingPlayerPaddle => {
            CURRENT_PLAYER_BLOOM_FULL
        }
        WorldOfTestKind::LostWithoutBloom => CURRENT_PLAYER_BLOOM_NONE,
    };

    const CURRENT_AI_BLOOM: i32 = 0;
    scene_state.ai_bloom = CURRENT_AI_BLOOM;

    match world_of_test {
        WorldOfTestKind::BallRightOfTheView => {}
        WorldOfTestKind::LostWithBloomingPlayerPaddle | WorldOfTestKind::LostWithoutBloom => {
            const CURRENT_STATUS: GameStatusKind = GameStatusKind::Lost;
            game.status = CURRENT_STATUS;
        }
    }

    const CURRENT_SECONDS: f32 = 0.0;
    draw(
        &mut game.renderer,
        game.camera,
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

    Some(game)
}

/// Returns how many sprites of the atlas sprite the drawn world of the game of a test records.
#[must_use]
fn count_sprites_of_atlas_sprite_in_world(
    game: &GameInfo<'_>,
    atlas_sprite: AtlasSpriteKind,
) -> usize {
    let layer_size = game
        .renderer
        .atlases
        .as_ref()
        .map_or(IVec2::ZERO, |atlases| atlases.layer_size);
    let instance_lists_sprites: [&[SpriteInstance]; 2] = [
        &game.renderer.world.sprites,
        &game.renderer.world.sprites_bloomed,
    ];

    count_sprites_of_atlas_sprite(layer_size, &instance_lists_sprites, atlas_sprite)
}

/// Draws the lost game scene with the blooming player paddle on the GPU of a test, and checks
/// that it records at least one sprite of the atlas sprite.
fn expect_that_lost_game_scene_with_blooming_player_paddle_records_sprite(
    atlas_sprite: AtlasSpriteKind,
) {
    let gpu_of_the_test = create_gpu_of_the_test();
    let Some(game) = draw_world_of_game_scene_of_test(
        gpu_of_the_test.as_ref(),
        WorldOfTestKind::LostWithBloomingPlayerPaddle,
    ) else {
        return;
    };

    let count_sprites_of_the_frame = count_sprites_of_atlas_sprite_in_world(&game, atlas_sprite);

    const EXPECTED_SPRITES_AT_LEAST: usize = 1;
    assert!(
        count_sprites_of_the_frame >= EXPECTED_SPRITES_AT_LEAST,
        "the sprites of the atlas sprite {atlas_sprite:?} the lost game scene records should be at least {EXPECTED_SPRITES_AT_LEAST}, it recorded {count_sprites_of_the_frame}"
    );
}

/// Draws the world of the game scene of the kind on the GPU of a test, reads the frame texture
/// back, and checks that every sprite of the scene reached its pixels.
fn expect_that_every_sprite_of_game_scene_reached_pixels_of_frame(world_of_test: WorldOfTestKind) {
    let gpu_of_the_test = create_gpu_of_the_test();
    let Some(game) = draw_world_of_game_scene_of_test(gpu_of_the_test.as_ref(), world_of_test)
    else {
        return;
    };
    let Some(gpu) = gpu_of_the_test.as_ref() else {
        return;
    };

    let snapshot_frame = game
        .renderer
        .world
        .target
        .as_ref()
        .and_then(|world_target| {
            download_texture_into_a_snapshot(
                FRAME_FORMAT,
                gpu,
                world_target,
                game.renderer.frame_size,
            )
        });
    assert!(snapshot_frame.is_some(), "the frame texture is read back");
    let snapshot_frame = snapshot_frame.unwrap_or_default();

    expect_that_every_sprite_of_scene_reached_pixels(
        &game.renderer.world.sprites,
        &game.renderer.world.sprites_bloomed,
        &game.renderer.world.waves,
        &game.renderer.ui.glyphs,
        game.camera,
        game.render_configuration.projection_size,
        "game",
        &snapshot_frame,
    );
}

#[test]
fn render_given_paddles_are_inside_view_of_game_camera_when_game_scene_is_drawn_then_paddle_sprite_is_recorded()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    let Some(game) = draw_world_of_game_scene_of_test(
        gpu_of_the_test.as_ref(),
        WorldOfTestKind::BallRightOfTheView,
    ) else {
        return;
    };

    let count_sprites_of_the_paddles =
        count_sprites_of_atlas_sprite_in_world(&game, AtlasSpriteKind::Paddle0);

    const EXPECTED_SPRITES_OF_THE_PADDLES_AT_LEAST: usize = 1;
    assert!(
        count_sprites_of_the_paddles >= EXPECTED_SPRITES_OF_THE_PADDLES_AT_LEAST,
        "the sprites the paddles inside the view of the camera of the game record should be at least {EXPECTED_SPRITES_OF_THE_PADDLES_AT_LEAST}, they recorded {count_sprites_of_the_paddles}"
    );
}

#[test]
fn render_given_ball_is_right_of_view_of_game_camera_when_game_scene_is_drawn_then_ball_sprite_is_not_recorded()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    let Some(game) = draw_world_of_game_scene_of_test(
        gpu_of_the_test.as_ref(),
        WorldOfTestKind::BallRightOfTheView,
    ) else {
        return;
    };

    let count_sprites_of_the_ball =
        count_sprites_of_atlas_sprite_in_world(&game, AtlasSpriteKind::Ball0);

    const EXPECTED_SPRITES_OF_THE_BALL: usize = 0;
    assert_eq!(
        count_sprites_of_the_ball, EXPECTED_SPRITES_OF_THE_BALL,
        "the sprites the ball outside the view of the camera of the game records should be {EXPECTED_SPRITES_OF_THE_BALL}, it recorded {count_sprites_of_the_ball}"
    );
}

#[test]
fn render_given_lost_game_scene_with_blooming_player_paddle_when_it_is_drawn_then_every_sprite_lies_inside_window()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    let Some(game) = draw_world_of_game_scene_of_test(
        gpu_of_the_test.as_ref(),
        WorldOfTestKind::LostWithBloomingPlayerPaddle,
    ) else {
        return;
    };

    let every_sprite_inside_window = is_every_sprite_inside_window(
        &game.renderer.world.sprites,
        &game.renderer.world.sprites_bloomed,
        &game.renderer.world.waves,
        &game.renderer.ui.glyphs,
        game.camera,
        game.render_configuration.projection_size,
    );

    const EXPECTED_EVERY_SPRITE_INSIDE_WINDOW: bool = true;
    assert_eq!(
        every_sprite_inside_window, EXPECTED_EVERY_SPRITE_INSIDE_WINDOW,
        "that every sprite of the game scene lies inside the window under the camera of the game should be {EXPECTED_EVERY_SPRITE_INSIDE_WINDOW}, it is {every_sprite_inside_window}"
    );
}

#[test]
fn render_given_lost_game_scene_with_blooming_player_paddle_when_it_is_drawn_then_paddle_sprite_is_recorded()
 {
    expect_that_lost_game_scene_with_blooming_player_paddle_records_sprite(
        AtlasSpriteKind::Paddle0,
    );
}

#[test]
fn render_given_lost_game_scene_with_blooming_player_paddle_when_it_is_drawn_then_ball_sprite_is_recorded()
 {
    expect_that_lost_game_scene_with_blooming_player_paddle_records_sprite(AtlasSpriteKind::Ball0);
}

#[test]
fn render_given_lost_game_scene_with_blooming_player_paddle_when_it_is_drawn_then_every_sprite_reaches_pixels_of_frame()
 {
    expect_that_every_sprite_of_game_scene_reached_pixels_of_frame(
        WorldOfTestKind::LostWithBloomingPlayerPaddle,
    );
}

#[test]
fn render_given_lost_game_scene_without_bloom_when_it_is_drawn_then_ai_paddle_records_a_wave_sprite()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    let Some(game) = draw_world_of_game_scene_of_test(
        gpu_of_the_test.as_ref(),
        WorldOfTestKind::LostWithoutBloom,
    ) else {
        return;
    };

    let count_wave_sprites = count_sprites_of_atlas_layer(&game.renderer.world.waves, ATLAS_INDEX);

    const EXPECTED_WAVE_SPRITES_AT_LEAST: usize = 1;
    assert!(
        count_wave_sprites >= EXPECTED_WAVE_SPRITES_AT_LEAST,
        "the sprites the ai paddle of the lost game records through the wave pipeline should be at least {EXPECTED_WAVE_SPRITES_AT_LEAST}, it records {count_wave_sprites}"
    );
}

#[test]
fn render_given_lost_game_scene_without_bloom_when_it_is_drawn_then_marked_menu_item_records_a_wave_glyph()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    let Some(game) = draw_world_of_game_scene_of_test(
        gpu_of_the_test.as_ref(),
        WorldOfTestKind::LostWithoutBloom,
    ) else {
        return;
    };

    let count_wave_glyphs =
        count_sprites_of_atlas_layer(&game.renderer.world.waves, FONT_PAGE_INDEX);

    const EXPECTED_WAVE_GLYPHS_AT_LEAST: usize = 1;
    assert!(
        count_wave_glyphs >= EXPECTED_WAVE_GLYPHS_AT_LEAST,
        "the glyphs the marked menu item of the lost game records through the wave pipeline should be at least {EXPECTED_WAVE_GLYPHS_AT_LEAST}, it records {count_wave_glyphs}"
    );
}

#[test]
fn render_given_lost_game_scene_without_bloom_when_it_is_drawn_then_every_sprite_reaches_pixels_of_frame()
 {
    expect_that_every_sprite_of_game_scene_reached_pixels_of_frame(
        WorldOfTestKind::LostWithoutBloom,
    );
}

#[test]
#[expect(clippy::too_many_lines, reason = "same steps as the Odin test")]
fn render_given_ai_paddle_is_at_rest_when_it_is_drawn_with_full_shake_then_it_reaches_pixels_right_of_its_place()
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

    game.current_scene = Some(SceneKind::Game(create_scene_game_state(
        SceneGameMenuChoiceKind::StartGame,
    )));
    let Some(scene_state) = read_scene_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test is created in the game scene",
    ) else {
        return;
    };

    const CURRENT_PADDLE_SIZE: IVec2 = IVec2::new(meters(0.32), 2 * METER);
    const CURRENT_PADDLE_Y: i32 = 4 * METER;
    scene_state.world_state.player_paddle = Paddle::new(
        IRect::new(
            meters(0.6),
            CURRENT_PADDLE_Y,
            CURRENT_PADDLE_SIZE.x,
            CURRENT_PADDLE_SIZE.y,
        ),
        IVec2::new(0, 0),
        6 * METER,
        0,
    );
    scene_state.world_state.ai_paddle = Paddle::new(
        IRect::new(
            meters(18.28),
            CURRENT_PADDLE_Y,
            CURRENT_PADDLE_SIZE.x,
            CURRENT_PADDLE_SIZE.y,
        ),
        IVec2::new(0, 0),
        meters(2.5),
        0,
    );
    scene_state.world_state.ball = Ball::new(
        ICircle::new(IVec2::new(meters(9.6), meters(5.4)), meters(0.16)),
        IVec2::new(0, 0),
        5 * METER,
    );
    scene_state.world_state.wall_above = IRect::new(-METER, -METER, meters(21.2), METER);
    scene_state.world_state.wall_below = IRect::new(-METER, meters(10.8), meters(21.2), METER);
    scene_state.world_state.wall_left = IRect::new(-METER, 0, METER, meters(10.8));
    scene_state.world_state.wall_right = IRect::new(meters(19.2), 0, METER, meters(10.8));

    const CURRENT_PLAYER_BLOOM: i32 = 0;
    scene_state.player_bloom = CURRENT_PLAYER_BLOOM;

    const CURRENT_AI_BLOOM: i32 = 0;
    scene_state.ai_bloom = CURRENT_AI_BLOOM;

    const CURRENT_SHAKE_AT_REST: i32 = 0;
    scene_state.shake = CURRENT_SHAKE_AT_REST;

    const CURRENT_SECONDS_SHAKE_TO_RIGHT: f32 = 0.0224;
    draw(
        &mut game.renderer,
        game.camera,
        game.current_scene.as_ref(),
        game.level,
        game.wins,
        game.settings.wins_per_level,
        game.status,
        &game.render_configuration,
        &game.render_configuration.font_page.glyphs,
        CURRENT_SECONDS_SHAKE_TO_RIGHT,
        PreviousTick::default(),
        1.0,
        &mut game.debug_info,
    );
    let snapshot_resting = game
        .renderer
        .world
        .target
        .as_ref()
        .and_then(|world_target| {
            download_texture_into_a_snapshot(
                FRAME_FORMAT,
                gpu,
                world_target,
                game.renderer.frame_size,
            )
        });

    let Some(scene_state) = read_scene_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test is created in the game scene",
    ) else {
        return;
    };

    const CURRENT_FULL_SHAKE: i32 = FIXED_POINT_ONE;
    scene_state.shake = CURRENT_FULL_SHAKE;
    draw(
        &mut game.renderer,
        game.camera,
        game.current_scene.as_ref(),
        game.level,
        game.wins,
        game.settings.wins_per_level,
        game.status,
        &game.render_configuration,
        &game.render_configuration.font_page.glyphs,
        CURRENT_SECONDS_SHAKE_TO_RIGHT,
        PreviousTick::default(),
        1.0,
        &mut game.debug_info,
    );
    let snapshot_shaking = game
        .renderer
        .world
        .target
        .as_ref()
        .and_then(|world_target| {
            download_texture_into_a_snapshot(
                FRAME_FORMAT,
                gpu,
                world_target,
                game.renderer.frame_size,
            )
        });
    assert!(
        snapshot_resting.is_some() && snapshot_shaking.is_some(),
        "the frame texture is read back with the resting and with the shaking paddles"
    );
    let snapshot_resting = snapshot_resting.unwrap_or_default();
    let snapshot_shaking = snapshot_shaking.unwrap_or_default();

    let Some(scene_state) = read_scene_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test is created in the game scene",
    ) else {
        return;
    };
    let collider_of_the_paddle = scene_state.world_state.ai_paddle.collider;
    let sprite_paddle = frame_of_sprite(AtlasSpriteKind::Paddle0);
    let place_paddle = calculate_place_on_screen_of_instance(
        determine_draw_position_based_on_world_position(IVec2::new(
            collider_of_the_paddle.x,
            collider_of_the_paddle.y,
        )),
        Vec2::new(sprite_paddle.w, sprite_paddle.h),
        game.camera,
    );

    const CURRENT_GAP_PAST_THE_WAVE: f32 = 8.0;
    const CURRENT_MARGIN_OF_THE_STRIP_Y: f32 = 10.0;
    const CURRENT_WIDTH_OF_THE_STRIP: f32 = 5.0;
    let strip_right_of_paddle = FRect::new(
        place_paddle.x + place_paddle.w + CURRENT_GAP_PAST_THE_WAVE,
        place_paddle.y + CURRENT_MARGIN_OF_THE_STRIP_Y,
        CURRENT_WIDTH_OF_THE_STRIP,
        2.0f32.mul_add(-CURRENT_MARGIN_OF_THE_STRIP_Y, place_paddle.h),
    );
    let strip_reached_only_when_shaking = is_rect_different_between_snapshots(
        &snapshot_shaking,
        &snapshot_resting,
        strip_right_of_paddle,
        game.render_configuration.projection_size,
    );

    const EXPECTED_STRIP_REACHED_ONLY_WHEN_SHAKING: bool = true;
    assert_eq!(
        strip_reached_only_when_shaking, EXPECTED_STRIP_REACHED_ONLY_WHEN_SHAKING,
        "that the shaking ai paddle reached pixels right of its place that the resting one did not should be {EXPECTED_STRIP_REACHED_ONLY_WHEN_SHAKING}, it is {strip_reached_only_when_shaking}"
    );
}

#[test]
#[expect(clippy::too_many_lines, reason = "same steps as the Odin test")]
fn render_given_player_paddle_is_at_rest_when_it_is_drawn_with_full_shake_then_it_reaches_pixels_right_of_its_place()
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

    game.current_scene = Some(SceneKind::Game(create_scene_game_state(
        SceneGameMenuChoiceKind::StartGame,
    )));
    let Some(scene_state) = read_scene_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test is created in the game scene",
    ) else {
        return;
    };

    const CURRENT_PADDLE_SIZE: IVec2 = IVec2::new(meters(0.32), 2 * METER);
    const CURRENT_PADDLE_Y: i32 = 4 * METER;
    scene_state.world_state.player_paddle = Paddle::new(
        IRect::new(
            meters(0.6),
            CURRENT_PADDLE_Y,
            CURRENT_PADDLE_SIZE.x,
            CURRENT_PADDLE_SIZE.y,
        ),
        IVec2::new(0, 0),
        6 * METER,
        0,
    );
    scene_state.world_state.ai_paddle = Paddle::new(
        IRect::new(
            meters(18.28),
            CURRENT_PADDLE_Y,
            CURRENT_PADDLE_SIZE.x,
            CURRENT_PADDLE_SIZE.y,
        ),
        IVec2::new(0, 0),
        meters(2.5),
        0,
    );
    scene_state.world_state.ball = Ball::new(
        ICircle::new(IVec2::new(meters(9.6), meters(5.4)), meters(0.16)),
        IVec2::new(0, 0),
        5 * METER,
    );
    scene_state.world_state.wall_above = IRect::new(-METER, -METER, meters(21.2), METER);
    scene_state.world_state.wall_below = IRect::new(-METER, meters(10.8), meters(21.2), METER);
    scene_state.world_state.wall_left = IRect::new(-METER, 0, METER, meters(10.8));
    scene_state.world_state.wall_right = IRect::new(meters(19.2), 0, METER, meters(10.8));

    const CURRENT_PLAYER_BLOOM: i32 = 0;
    scene_state.player_bloom = CURRENT_PLAYER_BLOOM;

    const CURRENT_AI_BLOOM: i32 = 0;
    scene_state.ai_bloom = CURRENT_AI_BLOOM;

    const CURRENT_SHAKE_AT_REST: i32 = 0;
    scene_state.shake = CURRENT_SHAKE_AT_REST;

    const CURRENT_SECONDS_SHAKE_TO_RIGHT: f32 = 0.0224;
    draw(
        &mut game.renderer,
        game.camera,
        game.current_scene.as_ref(),
        game.level,
        game.wins,
        game.settings.wins_per_level,
        game.status,
        &game.render_configuration,
        &game.render_configuration.font_page.glyphs,
        CURRENT_SECONDS_SHAKE_TO_RIGHT,
        PreviousTick::default(),
        1.0,
        &mut game.debug_info,
    );
    let snapshot_resting = game
        .renderer
        .world
        .target
        .as_ref()
        .and_then(|world_target| {
            download_texture_into_a_snapshot(
                FRAME_FORMAT,
                gpu,
                world_target,
                game.renderer.frame_size,
            )
        });

    let Some(scene_state) = read_scene_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test is created in the game scene",
    ) else {
        return;
    };

    const CURRENT_FULL_SHAKE: i32 = FIXED_POINT_ONE;
    scene_state.shake = CURRENT_FULL_SHAKE;
    draw(
        &mut game.renderer,
        game.camera,
        game.current_scene.as_ref(),
        game.level,
        game.wins,
        game.settings.wins_per_level,
        game.status,
        &game.render_configuration,
        &game.render_configuration.font_page.glyphs,
        CURRENT_SECONDS_SHAKE_TO_RIGHT,
        PreviousTick::default(),
        1.0,
        &mut game.debug_info,
    );
    let snapshot_shaking = game
        .renderer
        .world
        .target
        .as_ref()
        .and_then(|world_target| {
            download_texture_into_a_snapshot(
                FRAME_FORMAT,
                gpu,
                world_target,
                game.renderer.frame_size,
            )
        });
    assert!(
        snapshot_resting.is_some() && snapshot_shaking.is_some(),
        "the frame texture is read back with the resting and with the shaking paddles"
    );
    let snapshot_resting = snapshot_resting.unwrap_or_default();
    let snapshot_shaking = snapshot_shaking.unwrap_or_default();

    let Some(scene_state) = read_scene_state_in_game_scene(
        &mut game.current_scene,
        "the world of the test is created in the game scene",
    ) else {
        return;
    };
    let collider_of_the_paddle = scene_state.world_state.player_paddle.collider;
    let sprite_paddle = frame_of_sprite(AtlasSpriteKind::Paddle0);
    let place_paddle = calculate_place_on_screen_of_instance(
        determine_draw_position_based_on_world_position(IVec2::new(
            collider_of_the_paddle.x,
            collider_of_the_paddle.y,
        )),
        Vec2::new(sprite_paddle.w, sprite_paddle.h),
        game.camera,
    );

    const CURRENT_GAP_PAST_THE_WAVE: f32 = 8.0;
    const CURRENT_MARGIN_OF_THE_STRIP_Y: f32 = 10.0;
    const CURRENT_WIDTH_OF_THE_STRIP: f32 = 5.0;
    let strip_right_of_paddle = FRect::new(
        place_paddle.x + place_paddle.w + CURRENT_GAP_PAST_THE_WAVE,
        place_paddle.y + CURRENT_MARGIN_OF_THE_STRIP_Y,
        CURRENT_WIDTH_OF_THE_STRIP,
        2.0f32.mul_add(-CURRENT_MARGIN_OF_THE_STRIP_Y, place_paddle.h),
    );
    let strip_reached_only_when_shaking = is_rect_different_between_snapshots(
        &snapshot_shaking,
        &snapshot_resting,
        strip_right_of_paddle,
        game.render_configuration.projection_size,
    );

    const EXPECTED_STRIP_REACHED_ONLY_WHEN_SHAKING: bool = true;
    assert_eq!(
        strip_reached_only_when_shaking, EXPECTED_STRIP_REACHED_ONLY_WHEN_SHAKING,
        "that the shaking player paddle reached pixels right of its place that the resting one did not should be {EXPECTED_STRIP_REACHED_ONLY_WHEN_SHAKING}, it is {strip_reached_only_when_shaking}"
    );
}

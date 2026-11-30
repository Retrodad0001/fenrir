use fenrir_utils::graphics::NO_TINT_COLOR;
use fenrir_utils::math::{METER, convert_irect_to_frect};
use fenrir_utils::test_helpers::{
    Snapshot, calculate_rect_in_image_by_rect_projection, create_gpu_of_the_test,
    is_any_pixel_rect_different_from_background_by_difference,
    is_color_different_from_background_by_difference, read_pixel_image_by_place,
};
use fenrir_utils::types::{Camera2D, IRect};
use glam::{IVec2, Vec2};

use crate::atlas_sprites_generated::FRAME_OF_ASTEROID_SMALL_0;
use crate::core_game_info::GameInfo;
use crate::core_graphics::{read_gpu_of_game, read_layer_size_of_atlases};
use crate::core_rendering::{
    GraphicsKind, PIXELS_PER_METER, calculate_place_on_screen, calculate_screen_rect,
    describe_render_configuration, draw_atlas_sprite_when_visible,
};
use crate::core_scenes::SceneKind;
use crate::effect_analog::AnalogEffect;
use crate::scene_play::scene_play_render_frame;
use crate::test_helper::{
    TITLE_LOG_OF_THE_TESTS, is_rect_projection_on_snapshot, read_background_of_snapshot,
    read_snapshot_output,
};
use crate::{draw, switch_to_scene_play, try_initialize};

const BLACK_OUTSIDE_THE_CURVED_SCREEN: [u8; 4] = [0, 0, 0, 255];

#[must_use]
fn read_collider_of_asteroid_small_in_scene_play(
    current_scene: Option<&SceneKind>,
) -> Option<IRect> {
    match current_scene {
        Some(SceneKind::Play(scene_state)) => Some(scene_state.world_state.asteroid_small.collider),
        Some(SceneKind::MainMenu) | None => None,
    }
}

/// The output of a frame of the play scene drawn with its analog effect, and the rect of the
/// asteroid small in it.
struct AnalogFrameOfTest {
    snapshot_output: Snapshot,
    rect_of_the_asteroid_small: IRect,
}

/// Sets the game of the test up on the GPU, switches to the play scene and draws a frame with
/// the analog effect.
#[must_use]
fn draw_analog_frame_of_test() -> Option<AnalogFrameOfTest> {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    let game_initialized = gpu_of_the_test.as_ref().is_some_and(|gpu| {
        try_initialize(
            &mut game,
            TITLE_LOG_OF_THE_TESTS,
            GraphicsKind::Headless(gpu),
        )
    });
    assert!(game_initialized, "the game of the test is set up");
    let gpu = gpu_of_the_test.as_ref()?;

    switch_to_scene_play(&mut game.current_scene, game.settings);
    let collider_of_the_asteroid_small =
        read_collider_of_asteroid_small_in_scene_play(game.current_scene.as_ref());
    assert!(
        collider_of_the_asteroid_small.is_some(),
        "the world of the test is in the play scene"
    );
    let collider_of_the_asteroid_small = collider_of_the_asteroid_small?;

    const CURRENT_SECONDS: f32 = 2.0;
    draw(&mut game, CURRENT_SECONDS);

    let snapshot_output = read_snapshot_output(
        game.renderer.output_texture.as_ref(),
        game.renderer.frame_size,
        gpu,
    );
    assert!(snapshot_output.is_some(), "the output texture is read back");
    let snapshot_output = snapshot_output?;

    let rect_of_the_asteroid_small = calculate_rect_in_image_by_rect_projection(
        calculate_place_on_screen(
            convert_irect_to_frect(collider_of_the_asteroid_small, METER / PIXELS_PER_METER),
            game.camera,
        ),
        snapshot_output.size,
        game.render_configuration.projection_size,
    );
    Some(AnalogFrameOfTest {
        snapshot_output,
        rect_of_the_asteroid_small,
    })
}

#[test]
fn render_given_play_scene_has_analog_effect_when_frame_is_drawn_then_corner_of_output_texture_is_black_outside_curved_screen()
 {
    let Some(analog_frame) = draw_analog_frame_of_test() else {
        return;
    };

    const CURRENT_CORNER_OF_THE_OUTPUT: IVec2 = IVec2::new(0, 0);
    let corner_of_the_output = read_pixel_image_by_place(
        &analog_frame.snapshot_output.pixels,
        analog_frame.snapshot_output.size,
        CURRENT_CORNER_OF_THE_OUTPUT,
    );

    const CURRENT_DIFFERENCE_FROM_BLACK_AT_LEAST: i32 = 1;
    let corner_is_outside_the_curved_screen = !is_color_different_from_background_by_difference(
        corner_of_the_output,
        BLACK_OUTSIDE_THE_CURVED_SCREEN,
        CURRENT_DIFFERENCE_FROM_BLACK_AT_LEAST,
    );

    const EXPECTED_CORNER_IS_OUTSIDE_THE_CURVED_SCREEN: bool = true;
    assert_eq!(
        corner_is_outside_the_curved_screen, EXPECTED_CORNER_IS_OUTSIDE_THE_CURVED_SCREEN,
        "that the corner pixel {corner_of_the_output:?} of the output texture is the black outside the curved screen of the analog pass should be {EXPECTED_CORNER_IS_OUTSIDE_THE_CURVED_SCREEN}, it is {corner_is_outside_the_curved_screen}"
    );
}

#[test]
fn render_given_play_scene_has_analog_effect_when_frame_is_drawn_then_asteroid_small_reaches_its_rect_of_output_texture()
 {
    let Some(analog_frame) = draw_analog_frame_of_test() else {
        return;
    };

    const CURRENT_DIFFERENCE_OF_THE_PICTURE_AT_LEAST: i32 = 64;
    let asteroid_small_reached_output = is_any_pixel_rect_different_from_background_by_difference(
        &analog_frame.snapshot_output.pixels,
        analog_frame.snapshot_output.size,
        analog_frame.rect_of_the_asteroid_small,
        BLACK_OUTSIDE_THE_CURVED_SCREEN,
        CURRENT_DIFFERENCE_OF_THE_PICTURE_AT_LEAST,
    );

    const EXPECTED_ASTEROID_SMALL_REACHED_OUTPUT: bool = true;
    assert_eq!(
        asteroid_small_reached_output, EXPECTED_ASTEROID_SMALL_REACHED_OUTPUT,
        "that the analog pass drew the asteroid small of the frame target into its rect {:?} of the output texture should be {EXPECTED_ASTEROID_SMALL_REACHED_OUTPUT}, it is {asteroid_small_reached_output}",
        analog_frame.rect_of_the_asteroid_small
    );
}

#[test]
fn render_given_play_scene_has_analog_effect_turned_off_when_frame_is_drawn_then_asteroid_small_reaches_output_texture()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    let game_initialized = gpu_of_the_test.as_ref().is_some_and(|gpu| {
        try_initialize(
            &mut game,
            TITLE_LOG_OF_THE_TESTS,
            GraphicsKind::Headless(gpu),
        )
    });
    assert!(game_initialized, "the game of the test is set up");
    let Some(gpu) = gpu_of_the_test.as_ref() else {
        return;
    };

    switch_to_scene_play(&mut game.current_scene, game.settings);
    let collider_of_the_asteroid_small =
        read_collider_of_asteroid_small_in_scene_play(game.current_scene.as_ref());
    assert!(
        collider_of_the_asteroid_small.is_some(),
        "the world of the test is in the play scene"
    );
    let Some(collider_of_the_asteroid_small) = collider_of_the_asteroid_small else {
        return;
    };

    game.renderer.analog.analog_effect =
        AnalogEffect::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);

    const CURRENT_SECONDS: f32 = 0.0;
    draw(&mut game, CURRENT_SECONDS);

    let snapshot_output = read_snapshot_output(
        game.renderer.output_texture.as_ref(),
        game.renderer.frame_size,
        gpu,
    );
    assert!(snapshot_output.is_some(), "the output texture is read back");
    let snapshot_output = snapshot_output.unwrap_or_default();

    let asteroid_small_reached_output = is_rect_projection_on_snapshot(
        &snapshot_output,
        calculate_place_on_screen(
            convert_irect_to_frect(collider_of_the_asteroid_small, METER / PIXELS_PER_METER),
            game.camera,
        ),
        read_background_of_snapshot(&snapshot_output),
        game.render_configuration.projection_size,
    );

    const EXPECTED_ASTEROID_SMALL_REACHED_OUTPUT: bool = true;
    assert_eq!(
        asteroid_small_reached_output, EXPECTED_ASTEROID_SMALL_REACHED_OUTPUT,
        "that the asteroid small of the play scene reached the pixels of the output render target should be {EXPECTED_ASTEROID_SMALL_REACHED_OUTPUT}, it is {asteroid_small_reached_output}"
    );
}

const DIFFERENCE_OF_THE_ATLAS_SPRITE_AT_LEAST: i32 = 8;
const WIDTH_OF_THE_BANDS: i32 = 4;

/// The output of a play frame that holds only the atlas sprite `AsteroidSmall0`, the rect the
/// sprite is expected in, and the area of the bands around that rect.
struct AtlasSpriteFrameOfTest {
    snapshot_output: Snapshot,
    background: [u8; 4],
    expected_rect_on_the_output: IRect,
    area_of_the_bands: IRect,
}

/// An edge of the expected rect of the atlas sprite, with a band outside it.
#[derive(Debug, Clone, Copy)]
enum EdgeOfTheBand {
    Left,
    Top,
    Right,
    Bottom,
}

/// Sets the game of the test up on the GPU, places the atlas sprite `AsteroidSmall0` under a
/// zoomed camera and draws a play frame without the analog effect.
#[must_use]
#[expect(clippy::too_many_lines, reason = "same steps as the Odin test")]
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "same casts as the Odin test, on whole pixels of the projection"
)]
fn draw_atlas_sprite_asteroid_small_0_of_test() -> Option<AtlasSpriteFrameOfTest> {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    let game_initialized = gpu_of_the_test.as_ref().is_some_and(|gpu| {
        try_initialize(
            &mut game,
            TITLE_LOG_OF_THE_TESTS,
            GraphicsKind::Headless(gpu),
        )
    });
    assert!(game_initialized, "the game of the test is set up");
    let gpu = gpu_of_the_test.as_ref()?;

    switch_to_scene_play(&mut game.current_scene, game.settings);
    let in_the_play_scene = matches!(game.current_scene, Some(SceneKind::Play(_)));
    assert!(
        in_the_play_scene,
        "the world of the test is in the play scene"
    );

    const CURRENT_CORNER_OF_THE_CAMERA_X_IN_METERS: i32 = 4;
    const CURRENT_CORNER_OF_THE_CAMERA_Y_IN_METERS: i32 = 3;
    const CURRENT_ZOOM_OF_THE_CAMERA: i32 = 2;
    game.camera = Camera2D::new(
        IVec2::new(
            CURRENT_CORNER_OF_THE_CAMERA_X_IN_METERS * PIXELS_PER_METER,
            CURRENT_CORNER_OF_THE_CAMERA_Y_IN_METERS * PIXELS_PER_METER,
        ),
        CURRENT_ZOOM_OF_THE_CAMERA as f32,
    );

    let screen_rect = calculate_screen_rect(game.camera, game.render_configuration.projection_size);

    const CURRENT_FIRST_PLACE_X_IN_METERS: i32 = 5;
    const CURRENT_FIRST_PLACE_Y_IN_METERS: i32 = 4;
    let place_in_meters = IVec2::new(
        CURRENT_FIRST_PLACE_X_IN_METERS,
        CURRENT_FIRST_PLACE_Y_IN_METERS,
    );
    let source = FRAME_OF_ASTEROID_SMALL_0;
    let collider = IRect::new(
        place_in_meters.x * METER,
        place_in_meters.y * METER,
        source.w as i32 * METER / PIXELS_PER_METER,
        source.h as i32 * METER / PIXELS_PER_METER,
    );
    let draw_rect = convert_irect_to_frect(collider, METER / PIXELS_PER_METER);
    draw_atlas_sprite_when_visible(
        &mut game.renderer.world.sprites,
        source,
        Vec2::new(draw_rect.x, draw_rect.y),
        NO_TINT_COLOR,
        screen_rect,
        read_layer_size_of_atlases(game.renderer.atlases.as_ref()),
    );

    game.renderer.analog.analog_effect =
        AnalogEffect::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);

    const CURRENT_SECONDS: f32 = 0.0;
    scene_play_render_frame(
        &mut game.renderer,
        game.render_configuration
            .gpu_device
            .as_ref()
            .map(read_gpu_of_game),
        game.render_configuration.surface.as_ref(),
        game.render_configuration.frame_clear_color,
        game.render_configuration.projection,
        game.camera,
        CURRENT_SECONDS,
    );

    let snapshot_output = read_snapshot_output(
        game.renderer.output_texture.as_ref(),
        game.renderer.frame_size,
        gpu,
    );
    assert!(snapshot_output.is_some(), "the output texture is read back");
    let snapshot_output = snapshot_output?;

    let background = read_background_of_snapshot(&snapshot_output);
    let scale_of_the_output = Vec2::new(
        snapshot_output.size.x as f32 / game.render_configuration.projection_size.x as f32,
        snapshot_output.size.y as f32 / game.render_configuration.projection_size.y as f32,
    );
    let corner_on_the_projection = Vec2::new(
        ((place_in_meters.x - CURRENT_CORNER_OF_THE_CAMERA_X_IN_METERS)
            * PIXELS_PER_METER
            * CURRENT_ZOOM_OF_THE_CAMERA) as f32,
        ((place_in_meters.y - CURRENT_CORNER_OF_THE_CAMERA_Y_IN_METERS)
            * PIXELS_PER_METER
            * CURRENT_ZOOM_OF_THE_CAMERA) as f32,
    );
    let size_on_the_projection = Vec2::new(
        source.w * CURRENT_ZOOM_OF_THE_CAMERA as f32,
        source.h * CURRENT_ZOOM_OF_THE_CAMERA as f32,
    );
    let first_on_the_output = corner_on_the_projection * scale_of_the_output;
    let last_on_the_output =
        (corner_on_the_projection + size_on_the_projection) * scale_of_the_output;
    let expected_rect_on_the_output = IRect::new(
        first_on_the_output.x as i32,
        first_on_the_output.y as i32,
        last_on_the_output.x as i32 - first_on_the_output.x as i32,
        last_on_the_output.y as i32 - first_on_the_output.y as i32,
    );

    const CURRENT_DISTANCE_OF_THE_BANDS: i32 = 2;
    let reach_of_the_bands: i32 = CURRENT_DISTANCE_OF_THE_BANDS + WIDTH_OF_THE_BANDS;
    let area_of_the_bands = IRect::new(
        expected_rect_on_the_output.x - reach_of_the_bands,
        expected_rect_on_the_output.y - reach_of_the_bands,
        expected_rect_on_the_output.w + 2 * reach_of_the_bands,
        expected_rect_on_the_output.h + 2 * reach_of_the_bands,
    );
    let area_inside_the_output = area_of_the_bands.x >= 0
        && area_of_the_bands.y >= 0
        && area_of_the_bands.x + area_of_the_bands.w <= snapshot_output.size.x
        && area_of_the_bands.y + area_of_the_bands.h <= snapshot_output.size.y;
    assert!(
        area_inside_the_output,
        "the expected rect {expected_rect_on_the_output:?} of the atlas sprite AsteroidSmall0 with its bands lies inside the output texture of {}",
        snapshot_output.size
    );

    Some(AtlasSpriteFrameOfTest {
        snapshot_output,
        background,
        expected_rect_on_the_output,
        area_of_the_bands,
    })
}

/// Tells whether the atlas sprite reached the band outside the given edge of its expected rect.
#[must_use]
fn is_band_outside_edge_reached(
    atlas_sprite_frame: &AtlasSpriteFrameOfTest,
    edge_of_the_band: EdgeOfTheBand,
) -> bool {
    let area = atlas_sprite_frame.area_of_the_bands;
    let band = match edge_of_the_band {
        EdgeOfTheBand::Left => IRect::new(area.x, area.y, WIDTH_OF_THE_BANDS, area.h),
        EdgeOfTheBand::Top => IRect::new(area.x, area.y, area.w, WIDTH_OF_THE_BANDS),
        EdgeOfTheBand::Right => IRect::new(
            area.x + area.w - WIDTH_OF_THE_BANDS,
            area.y,
            WIDTH_OF_THE_BANDS,
            area.h,
        ),
        EdgeOfTheBand::Bottom => IRect::new(
            area.x,
            area.y + area.h - WIDTH_OF_THE_BANDS,
            area.w,
            WIDTH_OF_THE_BANDS,
        ),
    };
    is_any_pixel_rect_different_from_background_by_difference(
        &atlas_sprite_frame.snapshot_output.pixels,
        atlas_sprite_frame.snapshot_output.size,
        band,
        atlas_sprite_frame.background,
        DIFFERENCE_OF_THE_ATLAS_SPRITE_AT_LEAST,
    )
}

/// Draws the atlas sprite of the test and asserts that it does not reach the band outside the
/// given edge of its expected rect.
fn assert_band_outside_edge_is_not_reached(edge_of_the_band: EdgeOfTheBand) {
    let Some(atlas_sprite_frame) = draw_atlas_sprite_asteroid_small_0_of_test() else {
        return;
    };
    let atlas_sprite_reached_band =
        is_band_outside_edge_reached(&atlas_sprite_frame, edge_of_the_band);

    const EXPECTED_ATLAS_SPRITE_REACHED_BAND: bool = false;
    assert_eq!(
        atlas_sprite_reached_band, EXPECTED_ATLAS_SPRITE_REACHED_BAND,
        "that the atlas sprite AsteroidSmall0 reached the band outside the {edge_of_the_band:?} edge of its expected rect {:?} of the output texture should be {EXPECTED_ATLAS_SPRITE_REACHED_BAND}, it is {atlas_sprite_reached_band}",
        atlas_sprite_frame.expected_rect_on_the_output
    );
}

#[test]
fn render_given_atlas_sprite_asteroid_small_0_stands_under_zoomed_camera_when_play_frame_is_drawn_then_atlas_sprite_reaches_its_expected_rect_of_output_texture()
 {
    let Some(atlas_sprite_frame) = draw_atlas_sprite_asteroid_small_0_of_test() else {
        return;
    };
    let atlas_sprite_reached_output = is_any_pixel_rect_different_from_background_by_difference(
        &atlas_sprite_frame.snapshot_output.pixels,
        atlas_sprite_frame.snapshot_output.size,
        atlas_sprite_frame.expected_rect_on_the_output,
        atlas_sprite_frame.background,
        DIFFERENCE_OF_THE_ATLAS_SPRITE_AT_LEAST,
    );

    const EXPECTED_ATLAS_SPRITE_REACHED_OUTPUT: bool = true;
    assert_eq!(
        atlas_sprite_reached_output, EXPECTED_ATLAS_SPRITE_REACHED_OUTPUT,
        "that the atlas sprite AsteroidSmall0 of the play scene reached its expected rect {:?} of the output texture should be {EXPECTED_ATLAS_SPRITE_REACHED_OUTPUT}, it is {atlas_sprite_reached_output}",
        atlas_sprite_frame.expected_rect_on_the_output
    );
}

#[test]
fn render_given_atlas_sprite_asteroid_small_0_stands_under_zoomed_camera_when_play_frame_is_drawn_then_atlas_sprite_does_not_reach_band_outside_left_edge()
 {
    assert_band_outside_edge_is_not_reached(EdgeOfTheBand::Left);
}

#[test]
fn render_given_atlas_sprite_asteroid_small_0_stands_under_zoomed_camera_when_play_frame_is_drawn_then_atlas_sprite_does_not_reach_band_outside_top_edge()
 {
    assert_band_outside_edge_is_not_reached(EdgeOfTheBand::Top);
}

#[test]
fn render_given_atlas_sprite_asteroid_small_0_stands_under_zoomed_camera_when_play_frame_is_drawn_then_atlas_sprite_does_not_reach_band_outside_right_edge()
 {
    assert_band_outside_edge_is_not_reached(EdgeOfTheBand::Right);
}

#[test]
fn render_given_atlas_sprite_asteroid_small_0_stands_under_zoomed_camera_when_play_frame_is_drawn_then_atlas_sprite_does_not_reach_band_outside_bottom_edge()
 {
    assert_band_outside_edge_is_not_reached(EdgeOfTheBand::Bottom);
}

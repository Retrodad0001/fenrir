use fenrir_utils::graphics::NO_TINT_COLOR;
use fenrir_utils::math::METER;
use fenrir_utils::physics::get_collision_rec;
use fenrir_utils::test_helpers::{
    Snapshot, create_gpu_of_the_test, is_any_pixel_rect_different_from_background_by_difference,
};
use fenrir_utils::types::{Camera2D, FRect, IRect};
use glam::IVec2;

use crate::atlas_generated::{ATLAS_SPRITE_KINDS, AtlasSpriteKind};
use crate::atlas_sprites_generated::frame_of_sprite;
use crate::core_game_info::GameInfo;
use crate::core_game_settings::convert_meters_to_world_units as meters;
use crate::core_graphics::{PreviousTick, read_gpu_of_game};
use crate::core_rendering::{
    GraphicsKind, PIXELS_PER_METER, calculate_places_of_menu_choices, calculate_screen_rect,
    clear_lists_of_renderer, describe_render_configuration,
    determine_draw_position_based_on_world_position, draw_atlas_sprite_when_visible,
    draw_collapsing_frame,
};
use crate::read_menu_choice;
use crate::scene_game::scene_game_render_frame;
use crate::test_helper::{
    TITLE_LOG_OF_THE_TESTS, is_rect_image_different_between_snapshots, read_snapshot_output,
};
use crate::{MenuChoiceKind, draw, try_initialize};

#[test]
fn render_given_game_is_set_up_with_its_fonts_when_places_of_menu_choices_are_calculated_then_start_game_has_a_size()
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
        "the game of the test is set up with its window and the fonts that measure the menu"
    );

    let font_page = &game.render_configuration.font_page;
    let place_start_game = *read_menu_choice(
        &calculate_places_of_menu_choices(
            &game.render_configuration.menu_texts,
            &font_page.glyphs,
            font_page.line_height,
            game.render_configuration.projection_size,
            game.render_configuration.menu_title_y,
            game.render_configuration.menu_item_spacing,
        ),
        MenuChoiceKind::StartGame,
    );
    let place_measured = place_start_game.w > 0.0 && place_start_game.h > 0.0;

    const EXPECTED_PLACE_MEASURED: bool = true;
    assert_eq!(
        place_measured, EXPECTED_PLACE_MEASURED,
        "that the fonts of the game measure start game in the menu should be {EXPECTED_PLACE_MEASURED}, it is {place_measured} for the place {place_start_game:?}"
    );
}

/// The atlas sprites a test drew in a zoomed view, with the snapshots of the output texture
/// without and with them.
struct AtlasSpritesOnOutputOfTest {
    /// The expected place of each atlas sprite on the output texture.
    places_on_the_output: Vec<(AtlasSpriteKind, IRect)>,
    /// The output texture before the atlas sprites are drawn.
    snapshot_without_sprites: Snapshot,
    /// The output texture after the atlas sprites are drawn.
    snapshot_with_sprites: Snapshot,
}

/// A band just outside the expected place of an atlas sprite on the output texture.
#[derive(Clone, Copy, Debug)]
enum BandOutsideThePlaceKind {
    /// The band left of the place.
    Left,
    /// The band right of the place.
    Right,
    /// The band above the place.
    Above,
    /// The band below the place.
    Below,
}

/// Sets the game of a test up on the GPU of the test, draws every atlas sprite at a place of
/// its own in a zoomed view, and reads the output texture back without and with the atlas
/// sprites.
#[must_use]
#[expect(clippy::too_many_lines, reason = "same steps as the Odin test")]
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "same casts as the Odin test, on whole pixels of the projection"
)]
fn draw_every_atlas_sprite_in_zoomed_view_of_test() -> Option<AtlasSpritesOnOutputOfTest> {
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
    let gpu = gpu_of_the_test.as_ref()?;

    clear_lists_of_renderer(
        &mut game.renderer.world.sprites,
        &mut game.renderer.world.sprites_bloomed,
        &mut game.renderer.world.waves,
        &mut game.renderer.world.sprites_pipeline,
        &mut game.renderer.ui.glyphs,
        &mut game.renderer.post.frames,
    );

    const CURRENT_PROGRESS_OF_THE_COLLAPSE: f32 = 0.0;
    draw_collapsing_frame(
        &mut game.renderer.post.frames,
        CURRENT_PROGRESS_OF_THE_COLLAPSE,
        game.renderer.frame_size,
        game.renderer.post.width_collapse_start,
        game.render_configuration.projection_size,
    );

    const CURRENT_CORNER_X_OF_THE_CAMERA: i32 = 100;
    const CURRENT_CORNER_Y_OF_THE_CAMERA: i32 = 50;
    const CURRENT_ZOOM_FACTOR_OF_THE_CAMERA: f32 = 2.0;
    let camera = Camera2D::new(
        IVec2::new(
            CURRENT_CORNER_X_OF_THE_CAMERA,
            CURRENT_CORNER_Y_OF_THE_CAMERA,
        ),
        CURRENT_ZOOM_FACTOR_OF_THE_CAMERA,
    );

    const CURRENT_SECONDS: f32 = 0.0;
    scene_game_render_frame(
        &mut game.renderer,
        game.render_configuration
            .gpu_device
            .as_ref()
            .map(read_gpu_of_game),
        game.render_configuration.surface.as_ref(),
        game.render_configuration.projection,
        camera,
        CURRENT_SECONDS,
        &mut game.debug_info,
    );
    let snapshot_without_sprites = read_snapshot_output(
        gpu,
        game.renderer.output_texture.as_ref(),
        game.renderer.frame_size,
    );

    let screen_rect = calculate_screen_rect(camera, game.render_configuration.projection_size);
    let layer_size = game
        .renderer
        .atlases
        .as_ref()
        .map_or(IVec2::ZERO, |atlases| atlases.layer_size);
    let mut places_in_the_world = Vec::with_capacity(ATLAS_SPRITE_KINDS.len());
    for (index_of_the_sprite, atlas_sprite) in (0_i32..).zip(ATLAS_SPRITE_KINDS) {
        const CURRENT_FIRST_PLACE_IN_THE_WORLD: IVec2 = IVec2::new(meters(1.5), METER);
        const CURRENT_STEP_BETWEEN_THE_PLACES: i32 = meters(1.5);
        let place_of_the_sprite = IVec2::new(
            CURRENT_FIRST_PLACE_IN_THE_WORLD.x
                + index_of_the_sprite * CURRENT_STEP_BETWEEN_THE_PLACES,
            CURRENT_FIRST_PLACE_IN_THE_WORLD.y,
        );
        places_in_the_world.push((atlas_sprite, place_of_the_sprite));
        let source = frame_of_sprite(atlas_sprite);
        draw_atlas_sprite_when_visible(
            &mut game.renderer.world.sprites,
            source,
            determine_draw_position_based_on_world_position(place_of_the_sprite),
            NO_TINT_COLOR,
            screen_rect,
            layer_size,
        );
    }

    scene_game_render_frame(
        &mut game.renderer,
        game.render_configuration
            .gpu_device
            .as_ref()
            .map(read_gpu_of_game),
        game.render_configuration.surface.as_ref(),
        game.render_configuration.projection,
        camera,
        CURRENT_SECONDS,
        &mut game.debug_info,
    );
    let snapshot_with_sprites = read_snapshot_output(
        gpu,
        game.renderer.output_texture.as_ref(),
        game.renderer.frame_size,
    );
    assert!(
        snapshot_without_sprites.is_some() && snapshot_with_sprites.is_some(),
        "the output texture is read back without and with the atlas sprites"
    );
    let snapshot_without_sprites = snapshot_without_sprites.unwrap_or_default();
    let snapshot_with_sprites = snapshot_with_sprites.unwrap_or_default();

    let size_of_the_output = snapshot_with_sprites.size;
    let size_of_the_projection = game.render_configuration.projection_size;
    let places_on_the_output = places_in_the_world
        .into_iter()
        .map(|(atlas_sprite, place_in_the_world)| {
            let source = frame_of_sprite(atlas_sprite);
            let expected_place_on_the_projection = FRect::new(
                (place_in_the_world.x as f32 * PIXELS_PER_METER as f32 / METER as f32
                    - CURRENT_CORNER_X_OF_THE_CAMERA as f32)
                    * CURRENT_ZOOM_FACTOR_OF_THE_CAMERA,
                (place_in_the_world.y as f32 * PIXELS_PER_METER as f32 / METER as f32
                    - CURRENT_CORNER_Y_OF_THE_CAMERA as f32)
                    * CURRENT_ZOOM_FACTOR_OF_THE_CAMERA,
                source.w * CURRENT_ZOOM_FACTOR_OF_THE_CAMERA,
                source.h * CURRENT_ZOOM_FACTOR_OF_THE_CAMERA,
            );
            let first_x = (expected_place_on_the_projection.x * size_of_the_output.x as f32
                / size_of_the_projection.x as f32) as i32;
            let first_y = (expected_place_on_the_projection.y * size_of_the_output.y as f32
                / size_of_the_projection.y as f32) as i32;
            let last_x = ((expected_place_on_the_projection.x + expected_place_on_the_projection.w)
                * size_of_the_output.x as f32
                / size_of_the_projection.x as f32) as i32;
            let last_y = ((expected_place_on_the_projection.y + expected_place_on_the_projection.h)
                * size_of_the_output.y as f32
                / size_of_the_projection.y as f32) as i32;

            (
                atlas_sprite,
                IRect::new(first_x, first_y, last_x - first_x, last_y - first_y),
            )
        })
        .collect();

    Some(AtlasSpritesOnOutputOfTest {
        places_on_the_output,
        snapshot_without_sprites,
        snapshot_with_sprites,
    })
}

/// Returns the expected place of the atlas sprite on the output texture, or `None` when the
/// test did not draw the atlas sprite.
#[must_use]
fn read_expected_place_on_output_of_atlas_sprite(
    atlas_sprites_on_output: &AtlasSpritesOnOutputOfTest,
    atlas_sprite: AtlasSpriteKind,
) -> Option<IRect> {
    atlas_sprites_on_output
        .places_on_the_output
        .iter()
        .find_map(|&(atlas_sprite_drawn, place_on_the_output)| {
            (atlas_sprite_drawn == atlas_sprite).then_some(place_on_the_output)
        })
}

/// Returns the band just outside the expected place of an atlas sprite on the output texture,
/// or `None` when the ring that holds the bands does not lie inside the output texture.
#[must_use]
fn calculate_band_outside_the_place(
    expected_place_on_the_output: IRect,
    band: BandOutsideThePlaceKind,
    size_of_the_output: IVec2,
) -> Option<IRect> {
    const CURRENT_MARGIN_FOR_ROUNDING: i32 = 1;
    const CURRENT_WIDTH_OF_THE_BAND: i32 = 2;
    const CURRENT_DISTANCE_TO_THE_OUTER_EDGE: i32 =
        CURRENT_MARGIN_FOR_ROUNDING + CURRENT_WIDTH_OF_THE_BAND;
    let ring_around_the_place = IRect::new(
        expected_place_on_the_output.x - CURRENT_DISTANCE_TO_THE_OUTER_EDGE,
        expected_place_on_the_output.y - CURRENT_DISTANCE_TO_THE_OUTER_EDGE,
        expected_place_on_the_output.w + 2 * CURRENT_DISTANCE_TO_THE_OUTER_EDGE,
        expected_place_on_the_output.h + 2 * CURRENT_DISTANCE_TO_THE_OUTER_EDGE,
    );
    let rect_of_the_output = IRect::new(0, 0, size_of_the_output.x, size_of_the_output.y);
    if get_collision_rec(ring_around_the_place, rect_of_the_output) != ring_around_the_place {
        return None;
    }

    let band_outside_the_place = match band {
        BandOutsideThePlaceKind::Left => IRect::new(
            ring_around_the_place.x,
            ring_around_the_place.y,
            CURRENT_WIDTH_OF_THE_BAND,
            ring_around_the_place.h,
        ),
        BandOutsideThePlaceKind::Right => IRect::new(
            expected_place_on_the_output.x
                + expected_place_on_the_output.w
                + CURRENT_MARGIN_FOR_ROUNDING,
            ring_around_the_place.y,
            CURRENT_WIDTH_OF_THE_BAND,
            ring_around_the_place.h,
        ),
        BandOutsideThePlaceKind::Above => IRect::new(
            ring_around_the_place.x,
            ring_around_the_place.y,
            ring_around_the_place.w,
            CURRENT_WIDTH_OF_THE_BAND,
        ),
        BandOutsideThePlaceKind::Below => IRect::new(
            ring_around_the_place.x,
            expected_place_on_the_output.y
                + expected_place_on_the_output.h
                + CURRENT_MARGIN_FOR_ROUNDING,
            ring_around_the_place.w,
            CURRENT_WIDTH_OF_THE_BAND,
        ),
    };

    Some(band_outside_the_place)
}

/// Draws every atlas sprite of `ATLAS_SPRITE_KINDS` in a zoomed view on the GPU of a test, and
/// checks that no atlas sprite changed the pixels of the output texture in the `band` just
/// outside its expected place. An atlas sprite the test did not draw, or whose band does not lie
/// inside the output texture, counts as one that reached the band.
fn expect_that_no_atlas_sprite_reaches_band_outside_its_place(band: BandOutsideThePlaceKind) {
    let Some(atlas_sprites_on_output) = draw_every_atlas_sprite_in_zoomed_view_of_test() else {
        return;
    };

    let size_of_the_output = atlas_sprites_on_output.snapshot_with_sprites.size;
    let mut sprites_that_reach_the_band = Vec::new();
    for atlas_sprite in ATLAS_SPRITE_KINDS {
        let band_outside_the_place =
            read_expected_place_on_output_of_atlas_sprite(&atlas_sprites_on_output, atlas_sprite)
                .and_then(|expected_place_on_the_output| {
                    calculate_band_outside_the_place(
                        expected_place_on_the_output,
                        band,
                        size_of_the_output,
                    )
                });
        let atlas_sprite_reached_band =
            band_outside_the_place.is_none_or(|band_outside_the_place| {
                is_rect_image_different_between_snapshots(
                    &atlas_sprites_on_output.snapshot_with_sprites,
                    &atlas_sprites_on_output.snapshot_without_sprites,
                    band_outside_the_place,
                )
            });
        if atlas_sprite_reached_band {
            sprites_that_reach_the_band.push(atlas_sprite);
        }
    }

    const EXPECTED_SPRITES_THAT_REACH_THE_BAND: [AtlasSpriteKind; 0] = [];
    assert_eq!(
        sprites_that_reach_the_band, EXPECTED_SPRITES_THAT_REACH_THE_BAND,
        "the sprites that changed the pixels of the output texture in the band {band:?} just outside their expected place (or were not drawn, or whose band lies outside the output texture) should be {EXPECTED_SPRITES_THAT_REACH_THE_BAND:?}, they are {sprites_that_reach_the_band:?}"
    );
}

#[test]
fn render_given_there_is_an_atlas_with_sprites_in_a_zoomed_view_when_every_sprite_is_drawn_at_its_own_place_then_every_sprite_reaches_its_place()
 {
    let Some(atlas_sprites_on_output) = draw_every_atlas_sprite_in_zoomed_view_of_test() else {
        return;
    };

    let mut sprites_that_miss_their_place = Vec::new();
    for atlas_sprite in ATLAS_SPRITE_KINDS {
        let atlas_sprite_reached_its_place =
            read_expected_place_on_output_of_atlas_sprite(&atlas_sprites_on_output, atlas_sprite)
                .is_some_and(|expected_place_on_the_output| {
                    is_rect_image_different_between_snapshots(
                        &atlas_sprites_on_output.snapshot_with_sprites,
                        &atlas_sprites_on_output.snapshot_without_sprites,
                        expected_place_on_the_output,
                    )
                });
        if !atlas_sprite_reached_its_place {
            sprites_that_miss_their_place.push(atlas_sprite);
        }
    }

    const EXPECTED_SPRITES_THAT_MISS_THEIR_PLACE: [AtlasSpriteKind; 0] = [];
    assert_eq!(
        sprites_that_miss_their_place, EXPECTED_SPRITES_THAT_MISS_THEIR_PLACE,
        "the sprites that changed no pixels of the output texture inside their expected place (or were not drawn) should be {EXPECTED_SPRITES_THAT_MISS_THEIR_PLACE:?}, they are {sprites_that_miss_their_place:?}"
    );
}

#[test]
fn render_given_there_is_an_atlas_with_sprites_in_a_zoomed_view_when_every_sprite_is_drawn_at_its_own_place_then_no_sprite_reaches_band_outside_its_left_edge()
 {
    expect_that_no_atlas_sprite_reaches_band_outside_its_place(BandOutsideThePlaceKind::Left);
}

#[test]
fn render_given_there_is_an_atlas_with_sprites_in_a_zoomed_view_when_every_sprite_is_drawn_at_its_own_place_then_no_sprite_reaches_band_outside_its_top_edge()
 {
    expect_that_no_atlas_sprite_reaches_band_outside_its_place(BandOutsideThePlaceKind::Above);
}

#[test]
fn render_given_there_is_an_atlas_with_sprites_in_a_zoomed_view_when_every_sprite_is_drawn_at_its_own_place_then_no_sprite_reaches_band_outside_its_right_edge()
 {
    expect_that_no_atlas_sprite_reaches_band_outside_its_place(BandOutsideThePlaceKind::Right);
}

#[test]
fn render_given_there_is_an_atlas_with_sprites_in_a_zoomed_view_when_every_sprite_is_drawn_at_its_own_place_then_no_sprite_reaches_band_outside_its_bottom_edge()
 {
    expect_that_no_atlas_sprite_reaches_band_outside_its_place(BandOutsideThePlaceKind::Below);
}

#[test]
fn render_given_world_is_in_startup_scene_when_frame_is_drawn_then_old_tv_pass_draws_frame_onto_output_target()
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

    let snapshot_output = read_snapshot_output(
        gpu,
        game.renderer.output_texture.as_ref(),
        game.renderer.frame_size,
    );
    assert!(snapshot_output.is_some(), "the output texture is read back");
    let snapshot_output = snapshot_output.unwrap_or_default();

    const CURRENT_CLEAR_COLOR_OF_THE_POST_PASS: [u8; 4] = [0, 0, 0, 0];
    const CURRENT_DIFFERENCE_ON_OUTPUT_AT_LEAST: i32 = 64;
    let old_tv_reached_output = is_any_pixel_rect_different_from_background_by_difference(
        &snapshot_output.pixels,
        snapshot_output.size,
        IRect::new(0, 0, snapshot_output.size.x, snapshot_output.size.y),
        CURRENT_CLEAR_COLOR_OF_THE_POST_PASS,
        CURRENT_DIFFERENCE_ON_OUTPUT_AT_LEAST,
    );

    const EXPECTED_OLD_TV_REACHED_OUTPUT: bool = true;
    assert_eq!(
        old_tv_reached_output, EXPECTED_OLD_TV_REACHED_OUTPUT,
        "that the old tv pass drew the frame onto the output texture should be {EXPECTED_OLD_TV_REACHED_OUTPUT}, it is {old_tv_reached_output}"
    );
}

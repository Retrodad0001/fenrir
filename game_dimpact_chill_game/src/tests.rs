use fenrir_utils::graphics::NO_TINT_COLOR;
use fenrir_utils::math::{METER, convert_irect_to_frect};
use fenrir_utils::test_helpers::{
    Snapshot, create_gpu_of_the_test, download_texture_into_a_snapshot,
    is_any_pixel_rect_different_from_background_by_difference, read_pixel_image_by_place,
};
use fenrir_utils::types::{Camera2D, FRect, IRect};
use glam::{IVec2, Vec2};

use crate::atlas_generated::{ATLAS_SPRITE_KINDS, AtlasSpriteKind};
use crate::atlas_sprites_generated::frame_of_sprite;
use crate::core_game_info::GameInfo;
use crate::core_graphics::{read_gpu_of_game, read_layer_size_of_atlases};
use crate::core_input::{Input, WindowEvents};
use crate::core_rendering::{
    ATLAS_INDEX, GraphicsKind, HUD_FONT_ID, PIXELS_PER_METER, TEXT_FONT_ID, WINDOW_SIZE,
    are_frame_textures_present, clear_lists_of_renderer, draw_texture_rec,
};
use crate::render_test_helpers::{
    CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST, CURRENT_TITLE_OF_THE_LOG_OF_A_RENDER_TEST,
    draw_frame_and_take_snapshot, get_input_from_player_in_render_test,
    resize_window_of_render_test, stop_game_of_render_test,
};
use crate::scene_game::scene_game_render_frame;
use crate::test_helper::CURRENT_DIFFERENCE_AT_LEAST;
use crate::{set_up_game, try_initialize};

#[test]
fn render_given_window_of_test_size_when_frame_is_drawn_then_hud_font_page_holds_2_texels_per_unit()
{
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::default();
    let mut window_events = WindowEvents::default();
    let game_initialized = gpu_of_the_test.as_ref().is_some_and(|gpu| {
        try_initialize(
            &mut game,
            CURRENT_TITLE_OF_THE_LOG_OF_A_RENDER_TEST,
            GraphicsKind::Headless {
                gpu,
                window_size: WINDOW_SIZE,
            },
        )
    });
    assert!(game_initialized, "the game of the render test starts");

    set_up_game(&mut game);
    let window_resized = resize_window_of_render_test(
        &mut game,
        &mut window_events,
        CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
    );
    assert!(
        window_resized,
        "the window of the render test should take the size {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST}, it was resized {window_resized} and synced {window_resized}"
    );

    let mut frame_input = Input::new();
    get_input_from_player_in_render_test(&mut game, &mut window_events, &mut frame_input);
    assert_eq!(
        game.window_pixel_size, CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
        "the window of the render test should measure {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST} pixels after the change, it measures {}",
        game.window_pixel_size
    );

    let _snapshot = draw_frame_and_take_snapshot(&mut game);

    let texels_per_unit_of_the_hud = game
        .render_configuration
        .fonts
        .get(HUD_FONT_ID.0)
        .and_then(|font| font.page.as_ref())
        .map_or(0.0, |font_page| font_page.texels_per_unit);

    const EXPECTED_TEXELS_PER_UNIT_OF_THE_HUD: f32 = 2.0;
    assert_eq!(
        texels_per_unit_of_the_hud, EXPECTED_TEXELS_PER_UNIT_OF_THE_HUD,
        "the hud font page of a window of {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST} pixels should hold {EXPECTED_TEXELS_PER_UNIT_OF_THE_HUD} texels per unit, it holds {texels_per_unit_of_the_hud}"
    );

    stop_game_of_render_test(&mut game);
}

#[test]
fn render_given_window_of_test_size_when_frame_is_drawn_then_text_font_page_keeps_1_texel_per_unit()
{
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::default();
    let mut window_events = WindowEvents::default();
    let game_initialized = gpu_of_the_test.as_ref().is_some_and(|gpu| {
        try_initialize(
            &mut game,
            CURRENT_TITLE_OF_THE_LOG_OF_A_RENDER_TEST,
            GraphicsKind::Headless {
                gpu,
                window_size: WINDOW_SIZE,
            },
        )
    });
    assert!(game_initialized, "the game of the render test starts");

    set_up_game(&mut game);
    let window_resized = resize_window_of_render_test(
        &mut game,
        &mut window_events,
        CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
    );
    assert!(
        window_resized,
        "the window of the render test should take the size {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST}, it was resized {window_resized} and synced {window_resized}"
    );

    let mut frame_input = Input::new();
    get_input_from_player_in_render_test(&mut game, &mut window_events, &mut frame_input);
    assert_eq!(
        game.window_pixel_size, CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
        "the window of the render test should measure {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST} pixels after the change, it measures {}",
        game.window_pixel_size
    );

    let _snapshot = draw_frame_and_take_snapshot(&mut game);

    let texels_per_unit_of_the_text = game
        .render_configuration
        .fonts
        .get(TEXT_FONT_ID.0)
        .and_then(|font| font.page.as_ref())
        .map_or(0.0, |font_page| font_page.texels_per_unit);

    const EXPECTED_TEXELS_PER_UNIT_OF_THE_TEXT: f32 = 1.0;
    assert_eq!(
        texels_per_unit_of_the_text, EXPECTED_TEXELS_PER_UNIT_OF_THE_TEXT,
        "the text font page should keep {EXPECTED_TEXELS_PER_UNIT_OF_THE_TEXT} texel per unit after the window changed its size, it holds {texels_per_unit_of_the_text}"
    );

    stop_game_of_render_test(&mut game);
}

/// An atlas sprite drawn on a place of its own: the rect the sprite should cover on the output
/// texture, and the bands outside the edges of that rect it should not reach.
struct AtlasSpriteOnTheOutputTexture {
    /// The atlas sprite.
    atlas_sprite: AtlasSpriteKind,
    /// The rect the atlas sprite should cover on the output texture.
    rect: IRect,
    /// The bands outside the edges of the rect, each with the name of its edge.
    bands_and_edges_outside_the_rect: [(IRect, &'static str); 4],
}

/// The output texture of a frame that draws every atlas sprite on a place of its own, with the
/// atlas sprites and their rects on it.
struct EveryAtlasSpriteOnTheOutputTexture {
    /// The pixels of the output texture.
    snapshot: Snapshot,
    /// The pixel of the background of the output texture.
    pixel_of_the_background: [u8; 4],
    /// The atlas sprites with their rects.
    atlas_sprites: Vec<AtlasSpriteOnTheOutputTexture>,
}

/// Starts a render test, draws every atlas sprite on a place of its own under a zoomed camera,
/// reads the output texture back and works out the rect of every atlas sprite on it and the bands
/// outside that rect.
///
/// Returns the output texture with the atlas sprites, or `None` when it could not be read back.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "the helper follows the Odin test step by step"
)]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    reason = "same casts as the Odin test, on the few whole texels of a sprite frame, the place of an atlas sprite and the zoom of the camera"
)]
fn draw_every_atlas_sprite_on_its_own_place() -> Option<EveryAtlasSpriteOnTheOutputTexture> {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::default();
    let mut window_events = WindowEvents::default();
    let game_initialized = gpu_of_the_test.as_ref().is_some_and(|gpu| {
        try_initialize(
            &mut game,
            CURRENT_TITLE_OF_THE_LOG_OF_A_RENDER_TEST,
            GraphicsKind::Headless {
                gpu,
                window_size: WINDOW_SIZE,
            },
        )
    });
    assert!(game_initialized, "the game of the render test starts");

    let window_resized = resize_window_of_render_test(
        &mut game,
        &mut window_events,
        CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST,
    );
    assert!(
        window_resized,
        "the window of the render test should take the size {CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST}, it was resized {window_resized} and synced {window_resized}"
    );

    clear_lists_of_renderer(
        &mut game.renderer.world.sprites,
        &mut game.renderer.post.frames,
        &mut game.renderer.post.pipeline,
        &mut game.renderer.overlay.sprites,
        &mut game.renderer.ui.sprites,
    );

    const CURRENT_CORNER_OF_THE_CAMERA: IVec2 = IVec2::new(100, 50);
    const CURRENT_ZOOM_OF_THE_CAMERA: i32 = 2;
    game.renderer.world.camera = Camera2D::new(
        CURRENT_CORNER_OF_THE_CAMERA,
        CURRENT_ZOOM_OF_THE_CAMERA as f32,
    );
    let mut atlas_sprites_and_places_in_the_world: Vec<(AtlasSpriteKind, IRect)> =
        Vec::with_capacity(ATLAS_SPRITE_KINDS.len());
    for (index_of_the_atlas_sprite, atlas_sprite) in ATLAS_SPRITE_KINDS.into_iter().enumerate() {
        let source = frame_of_sprite(atlas_sprite);

        const CURRENT_SPRITES_PER_ROW: i32 = 6;
        let column = index_of_the_atlas_sprite as i32 % CURRENT_SPRITES_PER_ROW;
        let row = index_of_the_atlas_sprite as i32 / CURRENT_SPRITES_PER_ROW;

        const CURRENT_CORNER_OF_THE_FIRST_PLACE: IVec2 =
            IVec2::new(METER * 104 / 100, METER * 54 / 100);
        const CURRENT_STEP_BETWEEN_THE_PLACES: i32 = METER * 24 / 100;
        let place_in_the_world = IRect::new(
            CURRENT_CORNER_OF_THE_FIRST_PLACE.x + column * CURRENT_STEP_BETWEEN_THE_PLACES,
            CURRENT_CORNER_OF_THE_FIRST_PLACE.y + row * CURRENT_STEP_BETWEEN_THE_PLACES,
            source.w as i32 * (METER / PIXELS_PER_METER),
            source.h as i32 * (METER / PIXELS_PER_METER),
        );
        let frect_of_the_sprite =
            convert_irect_to_frect(place_in_the_world, METER / PIXELS_PER_METER);
        draw_texture_rec(
            &mut game.renderer.world.sprites,
            ATLAS_INDEX,
            read_layer_size_of_atlases(game.renderer.atlases.as_ref()),
            source,
            Vec2::new(frect_of_the_sprite.x, frect_of_the_sprite.y),
            NO_TINT_COLOR,
        );
        atlas_sprites_and_places_in_the_world.push((atlas_sprite, place_in_the_world));
    }

    draw_texture_rec(
        &mut game.renderer.post.frames,
        0,
        IVec2::new(1, 1),
        FRect::new(0.0, 0.0, 1.0, 1.0),
        Vec2::new(0.0, 0.0),
        NO_TINT_COLOR,
    );

    const CURRENT_DRAWS_UNTIL_THE_FRAME_TEXTURES_EXIST: usize = 10;
    for _ in 0..CURRENT_DRAWS_UNTIL_THE_FRAME_TEXTURES_EXIST {
        const CURRENT_TIME_IN_SECONDS: f32 = 0.0;
        scene_game_render_frame(
            &mut game.renderer,
            game.render_configuration
                .gpu_device
                .as_ref()
                .map(read_gpu_of_game),
            game.render_configuration.window.as_deref(),
            game.render_configuration.surface.as_mut(),
            game.render_configuration.window_size_without_window,
            game.render_configuration.frame_format,
            game.render_configuration.projection,
            game.render_configuration.screen_look.background_color,
            false,
            &mut game.debug_info,
            CURRENT_TIME_IN_SECONDS,
        );
        if are_frame_textures_present(
            game.renderer.world.target.as_ref(),
            game.renderer.output_texture.as_ref(),
        ) {
            break;
        }
    }

    let snapshot = game
        .render_configuration
        .gpu_device
        .as_ref()
        .map(read_gpu_of_game)
        .zip(game.renderer.output_texture.as_ref())
        .and_then(|(gpu_device, output_texture)| {
            download_texture_into_a_snapshot(
                game.render_configuration.frame_format,
                gpu_device,
                output_texture,
                game.renderer.frame_size,
            )
        });
    assert!(
        snapshot.is_some(),
        "the frame with every atlas sprite is read back"
    );
    let snapshot = snapshot?;

    let pixel_of_the_background =
        read_pixel_image_by_place(&snapshot.pixels, snapshot.size, IVec2::new(0, 0));
    let projection_size = game.render_configuration.projection_size;
    let mut atlas_sprites = Vec::with_capacity(atlas_sprites_and_places_in_the_world.len());
    for (atlas_sprite, place_in_the_world) in atlas_sprites_and_places_in_the_world {
        let left_in_pixels = place_in_the_world.x * PIXELS_PER_METER / METER;
        let top_in_pixels = place_in_the_world.y * PIXELS_PER_METER / METER;
        let width_in_pixels = place_in_the_world.w * PIXELS_PER_METER / METER;
        let height_in_pixels = place_in_the_world.h * PIXELS_PER_METER / METER;
        let expected_rect_on_the_output = IRect::new(
            (left_in_pixels - CURRENT_CORNER_OF_THE_CAMERA.x)
                * CURRENT_ZOOM_OF_THE_CAMERA
                * snapshot.size.x
                / projection_size.x,
            (top_in_pixels - CURRENT_CORNER_OF_THE_CAMERA.y)
                * CURRENT_ZOOM_OF_THE_CAMERA
                * snapshot.size.y
                / projection_size.y,
            width_in_pixels * CURRENT_ZOOM_OF_THE_CAMERA * snapshot.size.x / projection_size.x,
            height_in_pixels * CURRENT_ZOOM_OF_THE_CAMERA * snapshot.size.y / projection_size.y,
        );

        const CURRENT_MARGIN_FOR_THE_ROUNDING: i32 = 2;
        const CURRENT_WIDTH_OF_A_BAND: i32 = 2;
        let reach_of_the_bands: i32 = CURRENT_MARGIN_FOR_THE_ROUNDING + CURRENT_WIDTH_OF_A_BAND;
        let rect_with_the_bands_inside_the_output = expected_rect_on_the_output.x
            - reach_of_the_bands
            >= 0
            && expected_rect_on_the_output.y - reach_of_the_bands >= 0
            && expected_rect_on_the_output.x + expected_rect_on_the_output.w + reach_of_the_bands
                <= snapshot.size.x
            && expected_rect_on_the_output.y + expected_rect_on_the_output.h + reach_of_the_bands
                <= snapshot.size.y;

        assert!(
            rect_with_the_bands_inside_the_output,
            "the rect {expected_rect_on_the_output:?} of the atlas sprite {atlas_sprite:?} with its bands lies inside the output texture of {}",
            snapshot.size
        );

        let bands_and_edges_outside_the_rect = [
            (
                IRect::new(
                    expected_rect_on_the_output.x - reach_of_the_bands,
                    expected_rect_on_the_output.y,
                    CURRENT_WIDTH_OF_A_BAND,
                    expected_rect_on_the_output.h,
                ),
                "left",
            ),
            (
                IRect::new(
                    expected_rect_on_the_output.x
                        + expected_rect_on_the_output.w
                        + CURRENT_MARGIN_FOR_THE_ROUNDING,
                    expected_rect_on_the_output.y,
                    CURRENT_WIDTH_OF_A_BAND,
                    expected_rect_on_the_output.h,
                ),
                "right",
            ),
            (
                IRect::new(
                    expected_rect_on_the_output.x,
                    expected_rect_on_the_output.y - reach_of_the_bands,
                    expected_rect_on_the_output.w,
                    CURRENT_WIDTH_OF_A_BAND,
                ),
                "top",
            ),
            (
                IRect::new(
                    expected_rect_on_the_output.x,
                    expected_rect_on_the_output.y
                        + expected_rect_on_the_output.h
                        + CURRENT_MARGIN_FOR_THE_ROUNDING,
                    expected_rect_on_the_output.w,
                    CURRENT_WIDTH_OF_A_BAND,
                ),
                "bottom",
            ),
        ];
        atlas_sprites.push(AtlasSpriteOnTheOutputTexture {
            atlas_sprite,
            rect: expected_rect_on_the_output,
            bands_and_edges_outside_the_rect,
        });
    }

    stop_game_of_render_test(&mut game);

    Some(EveryAtlasSpriteOnTheOutputTexture {
        snapshot,
        pixel_of_the_background,
        atlas_sprites,
    })
}

#[test]
fn render_given_there_is_an_atlas_with_sprites_when_every_sprite_is_drawn_on_its_own_place_then_every_atlas_sprite_reaches_its_rect()
 {
    let Some(output) = draw_every_atlas_sprite_on_its_own_place() else {
        return;
    };

    for AtlasSpriteOnTheOutputTexture {
        atlas_sprite, rect, ..
    } in output.atlas_sprites
    {
        let atlas_sprite_reached_its_rect =
            is_any_pixel_rect_different_from_background_by_difference(
                &output.snapshot.pixels,
                output.snapshot.size,
                rect,
                output.pixel_of_the_background,
                CURRENT_DIFFERENCE_AT_LEAST,
            );

        const EXPECTED_ATLAS_SPRITE_REACHED_ITS_RECT: bool = true;
        assert_eq!(
            atlas_sprite_reached_its_rect, EXPECTED_ATLAS_SPRITE_REACHED_ITS_RECT,
            "that the atlas sprite {atlas_sprite:?} changed the pixels of the output texture inside the rect {rect:?} should be {EXPECTED_ATLAS_SPRITE_REACHED_ITS_RECT}, it is {atlas_sprite_reached_its_rect}"
        );
    }
}

#[test]
fn render_given_there_is_an_atlas_with_sprites_when_every_sprite_is_drawn_on_its_own_place_then_no_atlas_sprite_reaches_band_outside_its_rect()
 {
    let Some(output) = draw_every_atlas_sprite_on_its_own_place() else {
        return;
    };

    for AtlasSpriteOnTheOutputTexture {
        atlas_sprite,
        rect,
        bands_and_edges_outside_the_rect,
    } in output.atlas_sprites
    {
        for (band, edge_of_the_band) in bands_and_edges_outside_the_rect {
            let atlas_sprite_reached_the_band =
                is_any_pixel_rect_different_from_background_by_difference(
                    &output.snapshot.pixels,
                    output.snapshot.size,
                    band,
                    output.pixel_of_the_background,
                    CURRENT_DIFFERENCE_AT_LEAST,
                );

            const EXPECTED_ATLAS_SPRITE_REACHED_THE_BAND: bool = false;
            assert_eq!(
                atlas_sprite_reached_the_band, EXPECTED_ATLAS_SPRITE_REACHED_THE_BAND,
                "that the atlas sprite {atlas_sprite:?} changed the pixels of the band {band:?} outside the {edge_of_the_band} edge of its rect {rect:?} should be {EXPECTED_ATLAS_SPRITE_REACHED_THE_BAND}, it is {atlas_sprite_reached_the_band}"
            );
        }
    }
}

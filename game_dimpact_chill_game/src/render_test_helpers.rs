//! The helpers the render tests of dimpact chill game share: the window and the frames of a render
//! test, the controls of the debug view, and the checks of the sprites and the pixels of a frame.

use fenrir_utils::asset_management::{AtlasArray, Pack};
use fenrir_utils::graphics::{
    Gpu, NO_TINT_COLOR, SpriteInstance, create_sprite_instance_from_page,
};
use fenrir_utils::math::{
    METER, NO_POINTER, calculate_cell_under_collider, convert_irect_to_frect,
    get_world_to_screen_2d,
};
use fenrir_utils::test_helpers::{
    Snapshot, are_images_same_within_difference, calculate_rect_in_image_by_rect_projection,
    download_texture_into_a_snapshot, is_color_different_from_background_by_difference,
    read_pixel_image_by_place,
};
use fenrir_utils::types::{Camera2D, FRect, IRect};
use glam::IVec2;

use crate::atlas_generated::AtlasSpriteKind;
use crate::atlas_sprites_generated::frame_of_sprite;
use crate::core_debug::stop_sdl_and_logging;
use crate::core_game_info::GameInfo;
use crate::core_graphics::{Font, Logo, read_gpu_of_game};
use crate::core_input::{Input, InputCommand, WindowEvents};
use crate::core_input_frame::get_input_from_player;
use crate::core_rendering::{
    ATLAS_INDEX, FONT_COUNT, LOGO_MAX, PIXELS_PER_METER, are_frame_textures_present,
};
use crate::core_scenes::SceneKind;
use crate::scene_game::calculate_collider_of_size_in_cell;
use crate::scenes::read_world_state_of_game;
use crate::test_helper::{
    CURRENT_DIFFERENCE_AT_LEAST, is_collider_on_snapshot, is_instance_on_snapshot,
};
use crate::view::determine_view_camera_based_on_debug_info;
use crate::world_constants::TILE_SIZE;
use crate::{DebugInfo, apply_debug_on_off_request, draw, update_controls_frame};

/// The size the window of a render test takes before the test draws.
pub(crate) const CURRENT_SIZE_OF_THE_WINDOW_OF_A_RENDER_TEST: IVec2 = IVec2::new(640, 360);
/// The title of the log of a render test: the title of the game with `_tests`.
pub(crate) const CURRENT_TITLE_OF_THE_LOG_OF_A_RENDER_TEST: &str = "dimpact_chill_game_tests";

/// The sprites a pass of quads draws, under the camera of the pass.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ListOfQuadPass<'a> {
    /// The name of the pass.
    pub(crate) name: &'static str,
    /// The sprites of the pass.
    pub(crate) instances: &'a [SpriteInstance],
    /// The camera of the pass.
    pub(crate) camera: Camera2D,
    /// Whether the pass draws the ui, which may cover the HUD.
    pub(crate) on_the_ui: bool,
}

/// Returns where a rectangle of the world lies on the screen under a camera.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "same casts as the Odin procedure, on whole pixels of the projection"
)]
pub(crate) fn calculate_place_on_screen(frect_world: FRect, camera: Camera2D) -> FRect {
    let top_left = get_world_to_screen_2d(
        IVec2::new(frect_world.x as i32, frect_world.y as i32),
        camera,
    );
    let bottom_right = get_world_to_screen_2d(
        IVec2::new(
            (frect_world.x + frect_world.w) as i32,
            (frect_world.y + frect_world.h) as i32,
        ),
        camera,
    );

    FRect::new(
        top_left.x as f32,
        top_left.y as f32,
        (bottom_right.x - top_left.x) as f32,
        (bottom_right.y - top_left.y) as f32,
    )
}

/// Returns the sprites of the world, the overlay and the ui passes with their cameras.
#[must_use]
pub(crate) const fn collect_lists_of_quad_passes<'a>(
    world_sprites: &'a [SpriteInstance],
    world_camera: Camera2D,
    overlay_sprites: &'a [SpriteInstance],
    overlay_camera: Camera2D,
    ui_sprites: &'a [SpriteInstance],
    ui_camera: Camera2D,
) -> [ListOfQuadPass<'a>; 3] {
    [
        ListOfQuadPass {
            name: "world",
            instances: world_sprites,
            camera: world_camera,
            on_the_ui: false,
        },
        ListOfQuadPass {
            name: "overlay",
            instances: overlay_sprites,
            camera: overlay_camera,
            on_the_ui: false,
        },
        ListOfQuadPass {
            name: "ui",
            instances: ui_sprites,
            camera: ui_camera,
            on_the_ui: true,
        },
    ]
}

/// Returns how many sprites of the passes show the whole frame of an atlas sprite.
#[must_use]
#[expect(
    clippy::float_cmp,
    reason = "the Odin procedure compares the uv rects exactly, as both come from the same frame of the atlas"
)]
pub(crate) fn count_instances_of_atlas_sprite(
    layer_size: IVec2,
    world_sprites: &[SpriteInstance],
    overlay_sprites: &[SpriteInstance],
    ui_sprites: &[SpriteInstance],
    atlas_sprite: AtlasSpriteKind,
) -> usize {
    let instance_of_the_frame = create_instance_of_atlas_sprite(layer_size, atlas_sprite);
    let mut result = 0;
    let sprites_of_the_passes = [world_sprites, overlay_sprites, ui_sprites];
    for sprites_of_the_pass in sprites_of_the_passes {
        for instance in sprites_of_the_pass {
            if instance.atlas_index == instance_of_the_frame.atlas_index
                && instance.uv_rect == instance_of_the_frame.uv_rect
            {
                result += 1;
            }
        }
    }

    result
}

/// Returns the sprite of the whole frame of an atlas sprite, without a place on the screen.
#[must_use]
pub(crate) fn create_instance_of_atlas_sprite(
    layer_size: IVec2,
    atlas_sprite: AtlasSpriteKind,
) -> SpriteInstance {
    let location_page = frame_of_sprite(atlas_sprite);

    create_sprite_instance_from_page(
        location_page,
        layer_size,
        FRect::new(0.0, 0.0, 0.0, 0.0),
        0.0,
        NO_TINT_COLOR,
        ATLAS_INDEX,
    )
}

/// Drags the debug camera in a frame of the controls of a render test.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn drag_debug_camera_in_render_test(
    debug_enabled: bool,
    debug_info: &mut DebugInfo,
    scene_kind: Option<&SceneKind>,
    hud_height: f32,
    projection_size: IVec2,
    font_page_format: wgpu::TextureFormat,
    font_page_width: i32,
    font_page_padding: i32,
    font_page_leading: f32,
    gpu_device: Option<&Gpu>,
    atlas_surface: Option<&image::RgbaImage>,
    logos: &[Logo; LOGO_MAX],
    fonts: &mut [Font; FONT_COUNT],
    asset_pack: &Pack,
    atlases: &mut Option<AtlasArray>,
    drag: IVec2,
) {
    let mut frame_input = Input::new();
    frame_input.commands.push_back(InputCommand::DebugMouseDrag);
    update_controls_frame(
        debug_enabled,
        debug_info,
        scene_kind,
        hud_height,
        projection_size,
        IVec2::ZERO,
        font_page_format,
        font_page_width,
        font_page_padding,
        font_page_leading,
        gpu_device,
        atlas_surface,
        logos,
        fonts,
        asset_pack,
        atlases,
        NO_POINTER,
        drag,
        &frame_input,
    );
}

/// Draws frames of the game until the frame textures exist, and reads the final frame texture
/// back. The Odin procedure takes the parts of the render configuration beside the game; the
/// Rust `draw` reads them from the game, so the game is all this procedure takes.
///
/// Returns `None` when the frame could not be read back.
#[must_use]
pub(crate) fn draw_frame_and_take_snapshot(game: &mut GameInfo<'_>) -> Option<Snapshot> {
    const CURRENT_DRAWS_UNTIL_THE_FRAME_TEXTURES_EXIST: usize = 10;
    for _ in 0..CURRENT_DRAWS_UNTIL_THE_FRAME_TEXTURES_EXIST {
        const CURRENT_TIME_IN_SECONDS: f32 = 0.0;
        const CURRENT_ALPHA_OF_THE_LAST_TICK: f32 = 1.0;
        draw(
            game,
            CURRENT_TIME_IN_SECONDS,
            None,
            CURRENT_ALPHA_OF_THE_LAST_TICK,
        );
        if are_frame_textures_present(
            game.renderer.world.target.as_ref(),
            game.renderer.output_texture.as_ref(),
        ) {
            break;
        }
    }

    let gpu_device = game
        .render_configuration
        .gpu_device
        .as_ref()
        .map(read_gpu_of_game)?;
    let output_texture = game.renderer.output_texture.as_ref()?;

    download_texture_into_a_snapshot(
        game.render_configuration.frame_format,
        gpu_device,
        output_texture,
        game.renderer.frame_size,
    )
}

/// Checks that a zoom of the debug camera after F12 takes a sprite of the ui pass of the scene to
/// a place apart inside the window, and that the sprite reaches the pixels before and after the
/// zoom.
#[expect(
    clippy::too_many_lines,
    reason = "the check follows the Odin procedure step by step"
)]
pub(crate) fn expect_that_camera_zoom_scales_scene_on_screen(
    game: &mut GameInfo<'_>,
    scene_kind_name: &str,
) {
    let snapshot_at_the_start = draw_frame_and_take_snapshot(game);
    assert!(
        snapshot_at_the_start.is_some(),
        "the frame before F12 is read back"
    );
    let Some(snapshot_at_the_start) = snapshot_at_the_start else {
        return;
    };

    press_f12_in_render_test(
        &mut game.debug_enabled,
        &mut game.debug_info,
        game.camera,
        game.current_scene.as_ref(),
        game.render_configuration.screen_look.game.hud_height,
        game.render_configuration.projection_size,
        game.render_configuration.font_page_format,
        game.render_configuration.font_page_width,
        game.render_configuration.font_page_padding,
        game.render_configuration.font_page_leading,
        game.render_configuration
            .gpu_device
            .as_ref()
            .map(read_gpu_of_game),
        game.render_configuration.atlas_surface.as_ref(),
        &game.render_configuration.logos,
        &mut game.render_configuration.fonts,
        &game.asset_pack,
        &mut game.renderer.atlases,
    );
    let snapshot_before_the_zoom = draw_frame_and_take_snapshot(game);
    let camera_before_the_zoom = game.renderer.ui.camera;
    assert!(
        snapshot_before_the_zoom.is_some(),
        "the frame of the debug view before the zoom is read back"
    );
    let Some(snapshot_before_the_zoom) = snapshot_before_the_zoom else {
        return;
    };

    run_controls_with_commands_in_render_test(
        game.debug_enabled,
        &mut game.debug_info,
        game.current_scene.as_ref(),
        game.render_configuration.screen_look.game.hud_height,
        game.render_configuration.projection_size,
        game.render_configuration.font_page_format,
        game.render_configuration.font_page_width,
        game.render_configuration.font_page_padding,
        game.render_configuration.font_page_leading,
        game.render_configuration
            .gpu_device
            .as_ref()
            .map(read_gpu_of_game),
        game.render_configuration.atlas_surface.as_ref(),
        &game.render_configuration.logos,
        &mut game.render_configuration.fonts,
        &game.asset_pack,
        &mut game.renderer.atlases,
        &[InputCommand::DebugMouseZoomIn],
    );
    let snapshot_after_the_zoom = draw_frame_and_take_snapshot(game);
    let camera_after_the_zoom = game.renderer.ui.camera;
    assert!(
        snapshot_after_the_zoom.is_some(),
        "the frame of the debug view after the zoom is read back"
    );
    let Some(snapshot_after_the_zoom) = snapshot_after_the_zoom else {
        return;
    };

    let projection_size = game.render_configuration.projection_size;
    let mut frect_world_that_moved = FRect::default();
    let mut place_before_the_zoom = FRect::default();
    let mut place_after_the_zoom = FRect::default();
    let mut an_instance_moved = false;
    for instance in &game.renderer.ui.sprites {
        let frect_world = FRect::new(
            instance.pos.x,
            instance.pos.y,
            instance.size.x,
            instance.size.y,
        );
        let place_before = calculate_place_on_screen(frect_world, camera_before_the_zoom);
        let place_after = calculate_place_on_screen(frect_world, camera_after_the_zoom);
        let the_place_after_lies_inside_the_window = place_after.x >= 0.0
            && place_after.y >= 0.0
            && place_after.x + place_after.w <= projection_size.as_vec2().x
            && place_after.y + place_after.h <= projection_size.as_vec2().y;
        let the_instance_lies_lower = !an_instance_moved || place_after.y > place_after_the_zoom.y;
        if the_place_after_lies_inside_the_window
            && the_instance_lies_lower
            && !has_rect_intersection_float(place_before, place_after)
        {
            frect_world_that_moved = frect_world;
            place_before_the_zoom = place_before;
            place_after_the_zoom = place_after;
            an_instance_moved = true;
        }
    }

    assert!(
        an_instance_moved,
        "the zoom from {} to {} takes a sprite of the ui pipeline of the {} scene to a place apart inside the window, it takes none",
        camera_before_the_zoom.zoom_factor, camera_after_the_zoom.zoom_factor, scene_kind_name
    );

    let pixel_of_the_background = read_pixel_image_by_place(
        &snapshot_at_the_start.pixels,
        snapshot_at_the_start.size,
        IVec2::new(0, 0),
    );
    let the_sprite_reached_the_pixels_before_the_zoom = is_instance_on_snapshot(
        &snapshot_before_the_zoom,
        frect_world_that_moved,
        pixel_of_the_background,
        projection_size,
        camera_before_the_zoom,
    );
    assert!(
        the_sprite_reached_the_pixels_before_the_zoom,
        "the sprite of the {scene_kind_name} scene reaches the pixels at {place_before_the_zoom:?} under the camera before the zoom"
    );

    let the_sprite_reached_the_pixels_after_the_zoom = is_instance_on_snapshot(
        &snapshot_after_the_zoom,
        frect_world_that_moved,
        pixel_of_the_background,
        projection_size,
        camera_after_the_zoom,
    );

    const EXPECTED_THE_SPRITE_REACHED_THE_PIXELS: bool = true;
    assert_eq!(
        the_sprite_reached_the_pixels_after_the_zoom, EXPECTED_THE_SPRITE_REACHED_THE_PIXELS,
        "that the sprite of the {scene_kind_name} scene reached the pixels at {place_after_the_zoom:?} under the zoomed camera should be {EXPECTED_THE_SPRITE_REACHED_THE_PIXELS}, it is {the_sprite_reached_the_pixels_after_the_zoom}"
    );
}

/// Checks that the passes record at least one sprite of the whole frame of every atlas sprite.
///
/// Returns whether every atlas sprite is recorded.
#[must_use]
pub(crate) fn expect_that_every_atlas_sprite_is_recorded(
    layer_size: IVec2,
    world_sprites: &[SpriteInstance],
    overlay_sprites: &[SpriteInstance],
    ui_sprites: &[SpriteInstance],
    atlas_sprites: &[AtlasSpriteKind],
    scene_kind_name: &str,
) -> bool {
    let mut result = true;
    for atlas_sprite in atlas_sprites {
        let instances_recorded = count_instances_of_atlas_sprite(
            layer_size,
            world_sprites,
            overlay_sprites,
            ui_sprites,
            *atlas_sprite,
        );

        const EXPECTED_INSTANCES_OF_THE_FRAME_AT_LEAST: usize = 1;
        let instances_recorded_at_least =
            instances_recorded >= EXPECTED_INSTANCES_OF_THE_FRAME_AT_LEAST;
        assert!(
            instances_recorded_at_least,
            "the {scene_kind_name} scene should record at least {EXPECTED_INSTANCES_OF_THE_FRAME_AT_LEAST} sprite of the atlas sprite {atlas_sprite:?}, it recorded {instances_recorded}"
        );
        if !instances_recorded_at_least {
            result = false;
        }
    }

    result
}

/// Checks that the overlay pass records the collider frame, and that the collider of the player,
/// of every enemy, bomb and destructible wall changed the pixels between a frame without and a
/// frame with the colliders.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn expect_that_every_collider_reached_pixels(
    debug_enabled: bool,
    debug_camera: Camera2D,
    camera: Camera2D,
    scene_kind: Option<&SceneKind>,
    bomb_size: i32,
    layer_size: IVec2,
    overlay_sprites: &[SpriteInstance],
    projection_size: IVec2,
    snapshot_without_the_colliders: &Snapshot,
    snapshot_with_the_colliders: &Snapshot,
) {
    let instance_of_the_frame =
        create_instance_of_atlas_sprite(layer_size, AtlasSpriteKind::Collider0);
    let [
        left_of_the_frame,
        top_of_the_frame,
        right_of_the_frame,
        bottom_of_the_frame,
    ] = instance_of_the_frame.uv_rect;
    let mut count_of_the_collider_sprites = 0;
    for instance in overlay_sprites {
        let [left, top, right, bottom] = instance.uv_rect;
        let inside_the_frame = instance.atlas_index == instance_of_the_frame.atlas_index
            && left >= left_of_the_frame
            && top >= top_of_the_frame
            && right <= right_of_the_frame
            && bottom <= bottom_of_the_frame;
        if inside_the_frame {
            count_of_the_collider_sprites += 1;
        }
    }

    const EXPECTED_COLLIDER_SPRITES_AT_LEAST: usize = 1;
    assert!(
        count_of_the_collider_sprites >= EXPECTED_COLLIDER_SPRITES_AT_LEAST,
        "the overlay pass should record at least {EXPECTED_COLLIDER_SPRITES_AT_LEAST} sprite of the collider frame, it recorded {count_of_the_collider_sprites}"
    );

    let world_state_game = read_world_state_of_game(scene_kind);
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let mut colliders: Vec<IRect> = Vec::new();
    colliders.push(world_state_game.player.collider);
    colliders.extend(
        world_state_game
            .enemies
            .get(..world_state_game.enemy_count)
            .unwrap_or(&[])
            .iter()
            .map(|enemy| enemy.collider),
    );
    for cell in world_state_game
        .bombs
        .get(..world_state_game.bomb_count)
        .unwrap_or(&[])
        .iter()
        .map(|bomb| &bomb.cell)
    {
        colliders.push(calculate_collider_of_size_in_cell(
            *cell, bomb_size, TILE_SIZE,
        ));
    }
    for cell in world_state_game
        .level_grid
        .walls_destructible
        .get(..world_state_game.level_grid.wall_destructible_count)
        .unwrap_or(&[])
        .iter()
        .map(|wall| &wall.cell)
    {
        colliders.push(calculate_collider_of_size_in_cell(
            *cell, TILE_SIZE, TILE_SIZE,
        ));
    }

    let camera_of_the_view =
        determine_view_camera_based_on_debug_info(debug_enabled, debug_camera, camera, scene_kind);
    for collider in colliders {
        let the_collider_reached_the_pixels = is_collider_different_between_snapshots(
            snapshot_with_the_colliders,
            snapshot_without_the_colliders,
            collider,
            projection_size,
            camera_of_the_view,
        );

        const EXPECTED_THE_COLLIDER_REACHED_THE_PIXELS: bool = true;
        assert_eq!(
            the_collider_reached_the_pixels, EXPECTED_THE_COLLIDER_REACHED_THE_PIXELS,
            "that the collider sprite at {collider:?} reached the pixels should be {EXPECTED_THE_COLLIDER_REACHED_THE_PIXELS}, it is {the_collider_reached_the_pixels}"
        );
    }
}

/// Checks that the player and every enemy, bomb, wall, the door, every pickup, explosion and
/// particle of the world reached the pixels of a frame.
#[expect(
    clippy::too_many_lines,
    reason = "the check follows the Odin procedure step by step"
)]
pub(crate) fn expect_that_every_entity_of_world_reached_pixels(
    debug_enabled: bool,
    debug_camera: Camera2D,
    camera: Camera2D,
    scene_kind: Option<&SceneKind>,
    bomb_size: i32,
    projection_size: IVec2,
    snapshot: &Snapshot,
) {
    let world_state_game = read_world_state_of_game(scene_kind);
    assert!(
        world_state_game.is_some(),
        "the world of the test is in the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    let camera_of_the_view =
        determine_view_camera_based_on_debug_info(debug_enabled, debug_camera, camera, scene_kind);
    let pixel_of_the_background =
        read_pixel_image_by_place(&snapshot.pixels, snapshot.size, IVec2::new(0, 0));

    let mut colliders_and_names_of_the_entities: Vec<(IRect, &'static str)> = Vec::new();

    colliders_and_names_of_the_entities.push((world_state_game.player.collider, "player"));
    for collider in world_state_game
        .enemies
        .get(..world_state_game.enemy_count)
        .unwrap_or(&[])
        .iter()
        .map(|enemy| &enemy.collider)
    {
        colliders_and_names_of_the_entities.push((*collider, "enemy"));
    }

    for cell in world_state_game
        .bombs
        .get(..world_state_game.bomb_count)
        .unwrap_or(&[])
        .iter()
        .map(|bomb| &bomb.cell)
    {
        colliders_and_names_of_the_entities.push((
            calculate_collider_of_size_in_cell(*cell, bomb_size, TILE_SIZE),
            "bomb",
        ));
    }

    for cell in world_state_game
        .level_grid
        .walls_solid
        .get(..world_state_game.level_grid.wall_solid_count)
        .unwrap_or(&[])
    {
        colliders_and_names_of_the_entities.push((
            calculate_collider_of_size_in_cell(*cell, TILE_SIZE, TILE_SIZE),
            "solid wall",
        ));
    }

    for cell in world_state_game
        .level_grid
        .walls_destructible
        .get(..world_state_game.level_grid.wall_destructible_count)
        .unwrap_or(&[])
        .iter()
        .map(|wall| &wall.cell)
    {
        colliders_and_names_of_the_entities.push((
            calculate_collider_of_size_in_cell(*cell, TILE_SIZE, TILE_SIZE),
            "destructible wall",
        ));
    }

    colliders_and_names_of_the_entities.push((
        calculate_collider_of_size_in_cell(
            world_state_game.level_grid.door.cell,
            TILE_SIZE,
            TILE_SIZE,
        ),
        "door",
    ));

    for cell in world_state_game
        .level_grid
        .pickups
        .get(..world_state_game.level_grid.pickup_count)
        .unwrap_or(&[])
        .iter()
        .map(|pickup| &pickup.cell)
    {
        colliders_and_names_of_the_entities.push((
            calculate_collider_of_size_in_cell(*cell, TILE_SIZE, TILE_SIZE),
            "pickup",
        ));
    }

    for cell in world_state_game
        .explosions
        .get(..world_state_game.explosion_count)
        .unwrap_or(&[])
        .iter()
        .map(|explosion| &explosion.cell)
    {
        colliders_and_names_of_the_entities.push((
            calculate_collider_of_size_in_cell(*cell, TILE_SIZE, TILE_SIZE),
            "explosion",
        ));
    }

    for particle in world_state_game
        .particles
        .get(..world_state_game.particle_count)
        .unwrap_or(&[])
    {
        colliders_and_names_of_the_entities.push((
            calculate_collider_of_size_in_cell(
                calculate_cell_under_collider(
                    IRect::new(particle.place.x, particle.place.y, 0, 0),
                    TILE_SIZE,
                ),
                particle.size,
                TILE_SIZE,
            ),
            "particle",
        ));
    }

    for (collider, name_of_the_entity) in colliders_and_names_of_the_entities {
        let the_entity_reached_the_pixels = is_collider_on_snapshot(
            snapshot,
            collider,
            pixel_of_the_background,
            projection_size,
            camera_of_the_view,
        );

        const EXPECTED_THE_ENTITY_REACHED_THE_PIXELS: bool = true;
        assert_eq!(
            the_entity_reached_the_pixels, EXPECTED_THE_ENTITY_REACHED_THE_PIXELS,
            "that the {name_of_the_entity} at {collider:?} reached the pixels should be {EXPECTED_THE_ENTITY_REACHED_THE_PIXELS}, it is {the_entity_reached_the_pixels}"
        );
    }
}

/// Checks that every sprite of the passes lies inside the window on the screen, and below the
/// HUD unless it is a sprite of the ui.
///
/// Returns whether every sprite lies inside the window.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn expect_that_every_sprite_lies_inside_window(
    hud_height: f32,
    projection_size: IVec2,
    world_sprites: &[SpriteInstance],
    world_camera: Camera2D,
    overlay_sprites: &[SpriteInstance],
    overlay_camera: Camera2D,
    ui_sprites: &[SpriteInstance],
    ui_camera: Camera2D,
    scene_kind_name: &str,
) -> bool {
    let mut result = true;
    for list_of_the_pass in collect_lists_of_quad_passes(
        world_sprites,
        world_camera,
        overlay_sprites,
        overlay_camera,
        ui_sprites,
        ui_camera,
    ) {
        let camera = list_of_the_pass.camera;
        let top_of_the_area = if list_of_the_pass.on_the_ui {
            0.0
        } else {
            hud_height
        };

        for instance in list_of_the_pass.instances {
            let frect = calculate_place_on_screen(
                FRect::new(
                    instance.pos.x,
                    instance.pos.y,
                    instance.size.x,
                    instance.size.y,
                ),
                camera,
            );
            let sprite_inside = frect.x >= 0.0
                && frect.y >= top_of_the_area
                && frect.x + frect.w <= projection_size.as_vec2().x
                && frect.y + frect.h <= projection_size.as_vec2().y;

            const EXPECTED_THE_SPRITE_INSIDE: bool = true;
            assert_eq!(
                sprite_inside, EXPECTED_THE_SPRITE_INSIDE,
                "that the sprite of the {} pass of the {scene_kind_name} scene at {frect:?} on the screen lies inside the window of {projection_size} below {top_of_the_area} under the camera {camera:?} should be {EXPECTED_THE_SPRITE_INSIDE}, it is {sprite_inside}",
                list_of_the_pass.name
            );
            if sprite_inside != EXPECTED_THE_SPRITE_INSIDE {
                result = false;
            }
        }
    }

    result
}

/// A sprite of an atlas the passes recorded: its uv rect, its layer and whether one of its
/// instances reached the pixels of the frame.
#[derive(Clone, Copy, Debug)]
struct SpriteRecordedOfTest {
    /// The uv rect of the sprite.
    sprite: FRect,
    /// The layer of the atlas the sprite lies on.
    layer: u32,
    /// Whether an instance of the sprite reached the pixels.
    reached: bool,
}

/// Checks that the passes record at least one sprite, and that every sprite of an atlas reached
/// the pixels of the frame at least once.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn expect_that_every_sprite_of_scene_reached_pixels(
    projection_size: IVec2,
    world_sprites: &[SpriteInstance],
    world_camera: Camera2D,
    overlay_sprites: &[SpriteInstance],
    overlay_camera: Camera2D,
    ui_sprites: &[SpriteInstance],
    ui_camera: Camera2D,
    snapshot: &Snapshot,
    scene_kind_name: &str,
) {
    let pixel_of_the_background =
        read_pixel_image_by_place(&snapshot.pixels, snapshot.size, IVec2::new(0, 0));
    let mut instance_count = 0;
    let mut sprites_recorded: Vec<SpriteRecordedOfTest> = Vec::new();
    for list_of_the_pass in collect_lists_of_quad_passes(
        world_sprites,
        world_camera,
        overlay_sprites,
        overlay_camera,
        ui_sprites,
        ui_camera,
    ) {
        for instance in list_of_the_pass.instances {
            instance_count += 1;
            let [left, top, right, bottom] = instance.uv_rect;
            let sprite = FRect::new(left, top, right - left, bottom - top);
            let sprite_index = sprites_recorded.iter().position(|recorded| {
                recorded.sprite == sprite && recorded.layer == instance.atlas_index
            });

            let sprite_index = sprite_index.unwrap_or_else(|| {
                sprites_recorded.push(SpriteRecordedOfTest {
                    sprite,
                    layer: instance.atlas_index,
                    reached: false,
                });
                sprites_recorded.len() - 1
            });

            if is_instance_on_snapshot(
                snapshot,
                FRect::new(
                    instance.pos.x,
                    instance.pos.y,
                    instance.size.x,
                    instance.size.y,
                ),
                pixel_of_the_background,
                projection_size,
                list_of_the_pass.camera,
            ) && let Some(recorded) = sprites_recorded.get_mut(sprite_index)
            {
                recorded.reached = true;
            }
        }
    }

    const EXPECTED_INSTANCES_AT_LEAST: usize = 1;
    assert!(
        instance_count >= EXPECTED_INSTANCES_AT_LEAST,
        "the {scene_kind_name} scene should record at least {EXPECTED_INSTANCES_AT_LEAST} instances, it recorded {instance_count}"
    );

    for SpriteRecordedOfTest {
        sprite: sprite_recorded,
        layer: layer_recorded,
        reached,
    } in sprites_recorded
    {
        const EXPECTED_THE_SPRITE_REACHED_THE_PIXELS: bool = true;
        assert_eq!(
            reached, EXPECTED_THE_SPRITE_REACHED_THE_PIXELS,
            "that the sprite at the uv rect {sprite_recorded:?} of the layer {layer_recorded} of the {scene_kind_name} scene reached the pixels at least once should be {EXPECTED_THE_SPRITE_REACHED_THE_PIXELS}, it is {reached}"
        );
    }
}

/// Checks that F12 shows the debug interface in the scene, and that the interface reached the
/// pixels of the frame after it.
pub(crate) fn expect_that_f12_shows_debug_interface_in_scene(
    game: &mut GameInfo<'_>,
    scene_kind_name: &str,
) {
    let snapshot_without_the_interface = draw_frame_and_take_snapshot(game);
    assert!(
        snapshot_without_the_interface.is_some(),
        "the frame without the debug interface is read back"
    );
    let Some(snapshot_without_the_interface) = snapshot_without_the_interface else {
        return;
    };

    press_f12_in_render_test(
        &mut game.debug_enabled,
        &mut game.debug_info,
        game.camera,
        game.current_scene.as_ref(),
        game.render_configuration.screen_look.game.hud_height,
        game.render_configuration.projection_size,
        game.render_configuration.font_page_format,
        game.render_configuration.font_page_width,
        game.render_configuration.font_page_padding,
        game.render_configuration.font_page_leading,
        game.render_configuration
            .gpu_device
            .as_ref()
            .map(read_gpu_of_game),
        game.render_configuration.atlas_surface.as_ref(),
        &game.render_configuration.logos,
        &mut game.render_configuration.fonts,
        &game.asset_pack,
        &mut game.renderer.atlases,
    );

    const EXPECTED_THE_INTERFACE_IS_SHOWN: bool = true;
    assert_eq!(
        game.debug_enabled, EXPECTED_THE_INTERFACE_IS_SHOWN,
        "that F12 shows the debug interface in the {scene_kind_name} scene should be {EXPECTED_THE_INTERFACE_IS_SHOWN}, it is {}",
        game.debug_enabled
    );

    const CURRENT_FRAMES_BEFORE_THE_INTERFACE_SHOWS: usize = 1;
    for _ in 0..CURRENT_FRAMES_BEFORE_THE_INTERFACE_SHOWS {
        let _snapshot_of_the_first_frame = draw_frame_and_take_snapshot(game);
    }

    let snapshot_with_the_interface = draw_frame_and_take_snapshot(game);
    assert!(
        snapshot_with_the_interface.is_some(),
        "the frame with the debug interface is read back"
    );
    let Some(snapshot_with_the_interface) = snapshot_with_the_interface else {
        return;
    };

    let the_interface_reached_the_pixels = !are_images_same_within_difference(
        &snapshot_with_the_interface.pixels,
        snapshot_with_the_interface.size,
        &snapshot_without_the_interface.pixels,
        snapshot_without_the_interface.size,
        CURRENT_DIFFERENCE_AT_LEAST,
    );

    const EXPECTED_THE_INTERFACE_REACHED_THE_PIXELS: bool = true;
    assert_eq!(
        the_interface_reached_the_pixels, EXPECTED_THE_INTERFACE_REACHED_THE_PIXELS,
        "that the debug interface reached the pixels of the {scene_kind_name} scene after F12 should be {EXPECTED_THE_INTERFACE_REACHED_THE_PIXELS}, it is {the_interface_reached_the_pixels}"
    );
}

/// Checks that the debug interface does not show without F12, and that every sprite of the scene
/// reached the pixels of the frame. The Odin procedure takes the renderer and the parts of the
/// render configuration beside the game; Rust reads them from the game, as `draw` does.
pub(crate) fn expect_that_scene_reaches_screen_without_debug_interface(
    game: &mut GameInfo<'_>,
    scene_kind_name: &str,
) {
    const EXPECTED_THE_INTERFACE_IS_SHOWN: bool = false;
    assert_eq!(
        game.debug_enabled, EXPECTED_THE_INTERFACE_IS_SHOWN,
        "that the debug interface of the {scene_kind_name} scene is shown without F12 should be {EXPECTED_THE_INTERFACE_IS_SHOWN}, it is {}",
        game.debug_enabled
    );

    let snapshot = draw_frame_and_take_snapshot(game);
    assert!(snapshot.is_some(), "the frame of the scene is read back");
    let Some(snapshot) = snapshot else {
        return;
    };

    expect_that_every_sprite_of_scene_reached_pixels(
        game.render_configuration.projection_size,
        &game.renderer.world.sprites,
        game.renderer.world.camera,
        &game.renderer.overlay.sprites,
        game.renderer.overlay.camera,
        &game.renderer.ui.sprites,
        game.renderer.ui.camera,
        &snapshot,
        scene_kind_name,
    );
}

/// Reads the input of a frame of a render test: the game reads the events of its window, as the
/// Odin tests call `get_input_from_player` with the fields of the game.
pub(crate) fn get_input_from_player_in_render_test(
    game: &mut GameInfo<'_>,
    window_events: &mut WindowEvents,
    input: &mut Input,
) {
    get_input_from_player(
        game.debug_enabled,
        &mut game.debug_info,
        game.current_scene.as_ref(),
        game.render_configuration.screen_look.game.hud_height,
        game.render_configuration.projection_size,
        game.render_configuration.font_page_format,
        game.render_configuration.font_page_width,
        game.render_configuration.font_page_padding,
        game.render_configuration.font_page_leading,
        None,
        window_events,
        game.render_configuration.window.as_deref(),
        game.render_configuration.window_size_without_window,
        &mut game.window_size,
        &mut game.window_pixel_size,
        game.render_configuration
            .gpu_device
            .as_ref()
            .map(read_gpu_of_game),
        game.render_configuration.atlas_surface.as_ref(),
        &game.render_configuration.logos,
        &mut game.render_configuration.fonts,
        &game.asset_pack,
        &mut game.renderer.atlases,
        game.places_of_the_buttons,
        game.render_configuration.screen_look.startup.menu_choices,
        game.render_configuration.screen_look.quit_choices,
        input,
    );
}

/// Returns whether a collider of the world changed the pixels between two snapshots under a
/// camera.
#[must_use]
pub(crate) fn is_collider_different_between_snapshots(
    snapshot: &Snapshot,
    snapshot_other: &Snapshot,
    collider: IRect,
    projection_size: IVec2,
    camera: Camera2D,
) -> bool {
    is_place_different_between_snapshots(
        snapshot,
        snapshot_other,
        convert_irect_to_frect(collider, METER / PIXELS_PER_METER),
        projection_size,
        camera,
    )
}

/// Returns whether a sprite is read from the atlas of sprites, not from a font or a logo.
#[must_use]
pub(crate) const fn is_instance_of_sprite_atlas(atlas_index: u32) -> bool {
    atlas_index == ATLAS_INDEX
}

/// Returns whether a rectangle of the world changed the pixels between two snapshots under a
/// camera.
#[must_use]
pub(crate) fn is_place_different_between_snapshots(
    snapshot: &Snapshot,
    snapshot_other: &Snapshot,
    frect_world: FRect,
    projection_size: IVec2,
    camera: Camera2D,
) -> bool {
    let irect_image = calculate_rect_in_image_by_rect_projection(
        calculate_place_on_screen(frect_world, camera),
        snapshot.size,
        projection_size,
    );
    for y in irect_image.y..irect_image.y + irect_image.h {
        for x in irect_image.x..irect_image.x + irect_image.w {
            if is_color_different_from_background_by_difference(
                read_pixel_image_by_place(&snapshot.pixels, snapshot.size, IVec2::new(x, y)),
                read_pixel_image_by_place(
                    &snapshot_other.pixels,
                    snapshot_other.size,
                    IVec2::new(x, y),
                ),
                CURRENT_DIFFERENCE_AT_LEAST,
            ) {
                return true;
            }
        }
    }

    false
}

/// Presses F12 in a render test, and turns the wheel of the debug camera by notches.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
#[expect(
    clippy::similar_names,
    reason = "the command and the commands of the zoom keep the names of the Odin procedure"
)]
pub(crate) fn press_f12_and_zoom_debug_camera(
    debug_enabled: &mut bool,
    debug_info: &mut DebugInfo,
    camera: Camera2D,
    scene_kind: Option<&SceneKind>,
    hud_height: f32,
    projection_size: IVec2,
    font_page_format: wgpu::TextureFormat,
    font_page_width: i32,
    font_page_padding: i32,
    font_page_leading: f32,
    gpu_device: Option<&Gpu>,
    atlas_surface: Option<&image::RgbaImage>,
    logos: &[Logo; LOGO_MAX],
    fonts: &mut [Font; FONT_COUNT],
    asset_pack: &Pack,
    atlases: &mut Option<AtlasArray>,
    notches: usize,
    command_of_the_zoom: InputCommand,
) {
    press_f12_in_render_test(
        debug_enabled,
        debug_info,
        camera,
        scene_kind,
        hud_height,
        projection_size,
        font_page_format,
        font_page_width,
        font_page_padding,
        font_page_leading,
        gpu_device,
        atlas_surface,
        logos,
        fonts,
        asset_pack,
        atlases,
    );
    let commands_of_the_zoom = vec![command_of_the_zoom; notches];
    run_controls_with_commands_in_render_test(
        *debug_enabled,
        debug_info,
        scene_kind,
        hud_height,
        projection_size,
        font_page_format,
        font_page_width,
        font_page_padding,
        font_page_leading,
        gpu_device,
        atlas_surface,
        logos,
        fonts,
        asset_pack,
        atlases,
        &commands_of_the_zoom,
    );
}

/// Presses F12 in a frame of the controls of a render test, which shows or hides the debug
/// interface.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn press_f12_in_render_test(
    debug_enabled: &mut bool,
    debug_info: &mut DebugInfo,
    camera: Camera2D,
    scene_kind: Option<&SceneKind>,
    hud_height: f32,
    projection_size: IVec2,
    font_page_format: wgpu::TextureFormat,
    font_page_width: i32,
    font_page_padding: i32,
    font_page_leading: f32,
    gpu_device: Option<&Gpu>,
    atlas_surface: Option<&image::RgbaImage>,
    logos: &[Logo; LOGO_MAX],
    fonts: &mut [Font; FONT_COUNT],
    asset_pack: &Pack,
    atlases: &mut Option<AtlasArray>,
) {
    let mut frame_input = Input::new();
    frame_input
        .commands
        .push_back(InputCommand::RequestDebugOnOff);
    update_controls_frame(
        *debug_enabled,
        debug_info,
        scene_kind,
        hud_height,
        projection_size,
        IVec2::ZERO,
        font_page_format,
        font_page_width,
        font_page_padding,
        font_page_leading,
        gpu_device,
        atlas_surface,
        logos,
        fonts,
        asset_pack,
        atlases,
        NO_POINTER,
        IVec2::new(0, 0),
        &frame_input,
    );
    apply_debug_on_off_request(
        debug_enabled,
        debug_info,
        camera,
        scene_kind,
        &frame_input.commands,
    );
}

/// Gives the window of a render test a new size, as `sdl.SetWindowSize` and `sdl.SyncWindow`: the
/// game draws at the size from now on, and the next frame reads that the window was resized, as
/// SDL queues its event.
///
/// Returns whether the window took the size.
#[must_use]
pub(crate) fn resize_window_of_render_test(
    game: &mut GameInfo<'_>,
    window_events: &mut WindowEvents,
    size: IVec2,
) -> bool {
    let (Ok(width), Ok(height)) = (u32::try_from(size.x), u32::try_from(size.y)) else {
        return false;
    };

    game.render_configuration.window_size_without_window = size;
    window_events
        .events
        .push(winit::event::WindowEvent::Resized(
            winit::dpi::PhysicalSize::new(width, height),
        ));

    true
}

/// Runs a frame of the controls of a render test with commands.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn run_controls_with_commands_in_render_test(
    debug_enabled: bool,
    debug_info: &mut DebugInfo,
    scene_kind: Option<&SceneKind>,
    hud_height: f32,
    projection_size: IVec2,
    font_page_format: wgpu::TextureFormat,
    font_page_width: i32,
    font_page_padding: i32,
    font_page_leading: f32,
    gpu_device: Option<&Gpu>,
    atlas_surface: Option<&image::RgbaImage>,
    logos: &[Logo; LOGO_MAX],
    fonts: &mut [Font; FONT_COUNT],
    asset_pack: &Pack,
    atlases: &mut Option<AtlasArray>,
    commands: &[InputCommand],
) {
    let mut frame_input = Input::new();
    frame_input.commands.extend(commands.iter().copied());
    update_controls_frame(
        debug_enabled,
        debug_info,
        scene_kind,
        hud_height,
        projection_size,
        IVec2::ZERO,
        font_page_format,
        font_page_width,
        font_page_padding,
        font_page_leading,
        gpu_device,
        atlas_surface,
        logos,
        fonts,
        asset_pack,
        atlases,
        NO_POINTER,
        IVec2::new(0, 0),
        &frame_input,
    );
}

/// Stops the game of a render test, its audio, its debug interface and its log.
pub(crate) fn stop_game_of_render_test(game: &mut GameInfo<'_>) {
    tracing::debug!("dimpact_chill_game | the game has stopped");
    if game.audio_mixer.is_some() {
        tracing::debug!("dimpact_chill_game | the audio has stopped");
    }
    if game.debug_info.ui_started {
        game.debug_info.ui_started = false;
    }
    stop_sdl_and_logging();
}

/// Returns whether two rectangles of the screen overlap or touch, as `sdl.HasRectIntersectionFloat`
/// of the Odin tests: a rectangle with a negative size overlaps nothing.
#[must_use]
pub(crate) fn has_rect_intersection_float(first: FRect, second: FRect) -> bool {
    if first.w < 0.0 || first.h < 0.0 || second.w < 0.0 || second.h < 0.0 {
        return false;
    }

    let horizontal_min = first.x.max(second.x);
    let horizontal_max = (first.x + first.w).min(second.x + second.w);
    let vertical_min = first.y.max(second.y);
    let vertical_max = (first.y + first.h).min(second.y + second.h);

    horizontal_max >= horizontal_min && vertical_max >= vertical_min
}

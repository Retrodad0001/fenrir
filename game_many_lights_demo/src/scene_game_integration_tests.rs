use fenrir_utils::graphics::{FRAME_FORMAT, NO_TINT_COLOR, SpriteInstance};
use fenrir_utils::math::{calculate_center_frect, convert_irect_to_frect};
use fenrir_utils::physics::check_collision_frecs;
use fenrir_utils::test_helpers::{
    Snapshot, create_gpu_of_the_test, download_texture_into_a_snapshot,
};
use fenrir_utils::types::{Camera2D, FRect, IRect};
use glam::{IVec2, Vec2};

use crate::atlas_generated::{ATLAS_SPRITE_KINDS, AtlasSpriteKind};
use crate::atlas_sprites_generated::frame_of_sprite;
use crate::core_game_info::GameInfo;
use crate::core_game_settings::{GameSettings, convert_meters_to_world_units as meters};
use crate::core_graphics::{read_gpu_of_game, read_layer_size_of_atlases};
use crate::core_logging::stop_logging;
use crate::core_rendering::{
    ATLAS_INDEX, GraphicsKind, UNIT_OF_A_PIXEL, calculate_rect_of_wall_in_picture,
    clear_lists_of_renderer, describe_render_configuration, draw_texture_rec,
};
use crate::scene_game::{
    CAVE_HEIGHT_IN_PIXELS, CAVE_WIDTH_IN_PIXELS, SceneGameSimulationState, scene_game_draw,
    scene_game_render_frame,
};
use crate::test_helper::{
    CURRENT_FRAMES_BEFORE_THE_SNAPSHOT, DrawnFrameOfTest, InstanceListOfTest, LightAndWallOfTest,
    add_light_to_world, add_wall_to_world, calculate_place_covered_by_instance,
    calculate_place_on_screen, draw_and_read_window_into_a_drawn_frame,
    draw_and_read_window_into_a_snapshot, expect_that_every_atlas_sprite_is_recorded,
    expect_that_every_atlas_sprite_reached_pixels,
    expect_that_every_entity_of_world_reached_pixels,
    expect_that_every_list_of_scene_recorded_instances,
    expect_that_every_sprite_lies_inside_window, expect_that_every_sprite_of_scene_reached_pixels,
    is_any_texel_of_rect_changed_between_snapshots, is_place_changed_between_snapshots,
    is_place_on_snapshot, list_instance_lists_of_overlay, read_background_of_snapshot,
    read_world_state_of_game, start_logging_of_test,
};
use crate::{draw, switch_world_to_scene_of_game, try_set_up_demo};

const CURRENT_ID_OF_THE_ALL_AROUND_LIGHT: usize = 0;
const CURRENT_ID_OF_THE_TORCH: usize = 1;
const CURRENT_SIZE_OF_A_SAMPLE: i32 = meters(0.04);

#[must_use]
fn calculate_center_of_light_in_pixels(light_collider: IRect) -> Vec2 {
    calculate_center_frect(convert_irect_to_frect(light_collider, UNIT_OF_A_PIXEL))
}

#[must_use]
fn calculate_length_in_pixels(length: i32) -> f32 {
    let frect = convert_irect_to_frect(IRect::new(0, 0, length, length), UNIT_OF_A_PIXEL);

    frect.w
}

#[must_use]
fn count_overlay_instances_on_place_of_world(
    sprites: &[SpriteInstance],
    frect_world: FRect,
) -> usize {
    sprites
        .iter()
        .filter(|instance| {
            let frect_instance =
                calculate_place_covered_by_instance(instance.pos, instance.size, instance.rotation);
            check_collision_frecs(frect_instance, frect_world)
        })
        .count()
}

#[must_use]
fn is_place_of_world_changed_between_snapshots(
    camera: Camera2D,
    projection_size: IVec2,
    snapshot: &Snapshot,
    pixels_other: &[u8],
    frect_world: FRect,
) -> bool {
    is_place_changed_between_snapshots(
        snapshot,
        pixels_other,
        calculate_place_on_screen(frect_world, camera),
        projection_size,
    )
}

#[must_use]
fn is_place_of_world_different_from_background(
    camera: Camera2D,
    projection_size: IVec2,
    snapshot: &Snapshot,
    frect_world: FRect,
) -> bool {
    is_place_on_snapshot(
        snapshot,
        calculate_place_on_screen(frect_world, camera),
        read_background_of_snapshot(snapshot),
        projection_size,
    )
}

#[must_use]
fn read_collider_of_light(world_state: &SceneGameSimulationState, light_id: usize) -> IRect {
    world_state
        .lights
        .get(light_id)
        .map_or_else(IRect::default, |light| light.collider)
}

#[must_use]
fn read_collider_of_wall(world_state: &SceneGameSimulationState, wall_id: usize) -> IRect {
    world_state
        .walls
        .get(wall_id)
        .map_or_else(IRect::default, |wall| wall.collider)
}

/// What the frame of the test with a wall inside and a wall beside the view of the camera of the
/// game recorded for each wall.
#[derive(Clone, Copy, Debug)]
struct WallsInsideAndBesideViewOfTest {
    place_of_the_wall_inside: FRect,
    instances_of_the_wall_inside: usize,
    place_of_the_wall_beside: FRect,
    instances_of_the_wall_beside: usize,
}

/// Sets the demo of the test up on the GPU, adds a wall inside and a wall beside the view of the
/// camera of the game, draws a frame and counts the overlay instances on each wall.
#[must_use]
fn draw_walls_inside_and_beside_view_of_test() -> Option<WallsInsideAndBesideViewOfTest> {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    start_logging_of_test();

    let demo_set_up = gpu_of_the_test
        .as_ref()
        .is_some_and(|gpu| try_set_up_demo(&mut game, GraphicsKind::Headless(gpu)));
    assert!(demo_set_up, "the demo is set up");

    let game_settings = game.settings;
    let world_state_game = switch_world_to_scene_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world of the test switches to the game scene"
    );
    let world_state_game = world_state_game?;

    const CURRENT_CORNER_OF_THE_WALL_BESIDE_THE_VIEW: IVec2 = IVec2::new(meters(21.0), meters(5.0));
    const CURRENT_CORNER_OF_THE_WALL_INSIDE_THE_VIEW: IVec2 = IVec2::new(meters(5.0), meters(5.0));
    let corners_of_the_walls = [
        CURRENT_CORNER_OF_THE_WALL_INSIDE_THE_VIEW,
        CURRENT_CORNER_OF_THE_WALL_BESIDE_THE_VIEW,
    ];
    let mut places_of_the_walls = [FRect::default(); 2];
    for (corner, place_of_the_wall) in corners_of_the_walls
        .into_iter()
        .zip(places_of_the_walls.iter_mut())
    {
        let collider = IRect::new(
            corner.x,
            corner.y,
            game_settings.wall_thickness,
            game_settings.wall_length,
        );
        add_wall_to_world(
            &mut world_state_game.walls,
            &mut world_state_game.wall_count,
            collider,
        );
        *place_of_the_wall = convert_irect_to_frect(collider, UNIT_OF_A_PIXEL);
    }

    draw(&mut game, 1.0);

    let [place_of_the_wall_inside, place_of_the_wall_beside] = places_of_the_walls;
    let result = WallsInsideAndBesideViewOfTest {
        place_of_the_wall_inside,
        instances_of_the_wall_inside: count_overlay_instances_on_place_of_world(
            &game.renderer.overlay.sprites,
            place_of_the_wall_inside,
        ),
        place_of_the_wall_beside,
        instances_of_the_wall_beside: count_overlay_instances_on_place_of_world(
            &game.renderer.overlay.sprites,
            place_of_the_wall_beside,
        ),
    };

    stop_logging();

    Some(result)
}

#[test]
fn render_given_wall_inside_and_wall_beside_view_of_game_camera_when_frame_is_drawn_then_wall_inside_view_records_an_overlay_instance()
 {
    let Some(walls) = draw_walls_inside_and_beside_view_of_test() else {
        return;
    };

    const EXPECTED_INSTANCES_OF_THE_WALL_INSIDE_AT_LEAST: usize = 1;
    assert!(
        walls.instances_of_the_wall_inside >= EXPECTED_INSTANCES_OF_THE_WALL_INSIDE_AT_LEAST,
        "the wall at {:?} inside the view of the camera of the game should record at least {EXPECTED_INSTANCES_OF_THE_WALL_INSIDE_AT_LEAST} instance, it records {}",
        walls.place_of_the_wall_inside,
        walls.instances_of_the_wall_inside
    );
}

#[test]
fn render_given_wall_inside_and_wall_beside_view_of_game_camera_when_frame_is_drawn_then_wall_beside_view_records_no_overlay_instance()
 {
    let Some(walls) = draw_walls_inside_and_beside_view_of_test() else {
        return;
    };

    const EXPECTED_INSTANCES_OF_THE_WALL_BESIDE: usize = 0;
    assert_eq!(
        walls.instances_of_the_wall_beside, EXPECTED_INSTANCES_OF_THE_WALL_BESIDE,
        "the wall at {:?} beside the view of the camera of the game should record {EXPECTED_INSTANCES_OF_THE_WALL_BESIDE} instances, it records {}",
        walls.place_of_the_wall_beside, walls.instances_of_the_wall_beside
    );
}

/// Adds the all around light and the torch to a world, each with a wall below it.
fn add_all_around_light_torch_and_their_walls_to_world(
    world_state: &mut SceneGameSimulationState,
    game_settings: GameSettings,
) {
    const CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT: IVec2 = IVec2::new(meters(6.0), meters(5.4));
    const CURRENT_CENTER_OF_THE_TORCH: IVec2 = IVec2::new(meters(14.0), meters(5.4));
    let lights_and_walls = [
        LightAndWallOfTest {
            center: CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT,
            velocity: IVec2::new(game_settings.light_speed_slowest_meters_per_second, 0),
            size_of_the_wall: IVec2::new(game_settings.wall_length, game_settings.wall_thickness),
        },
        LightAndWallOfTest {
            center: CURRENT_CENTER_OF_THE_TORCH,
            velocity: IVec2::new(0, game_settings.light_speed_slowest_meters_per_second),
            size_of_the_wall: IVec2::new(game_settings.wall_thickness, game_settings.wall_length),
        },
    ];
    for light_and_wall in lights_and_walls {
        add_light_to_world(
            &mut world_state.lights,
            &mut world_state.light_count,
            light_and_wall.center,
            light_and_wall.velocity,
            game_settings.light_size,
        );

        const CURRENT_GAP_BETWEEN_THE_LIGHT_AND_ITS_WALL: i32 = meters(0.64);
        add_wall_to_world(
            &mut world_state.walls,
            &mut world_state.wall_count,
            IRect::new(
                light_and_wall.center.x - light_and_wall.size_of_the_wall.x / 2,
                light_and_wall.center.y
                    + game_settings.light_size / 2
                    + CURRENT_GAP_BETWEEN_THE_LIGHT_AND_ITS_WALL,
                light_and_wall.size_of_the_wall.x,
                light_and_wall.size_of_the_wall.y,
            ),
        );
    }
}

/// A list of instances the game scene records.
#[derive(Clone, Copy, Debug)]
enum ListOfGameSceneOfTest {
    LightGlows,
    LightTorches,
    CompositeFrames,
    OverlaySprites,
}

/// Sets the demo of the test up on the GPU, adds the all around light, the torch and their walls
/// to the game scene, draws a frame and checks that a list of the scene recorded instances.
fn expect_that_list_of_game_scene_recorded_instances(list: ListOfGameSceneOfTest) {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    start_logging_of_test();

    let demo_set_up = gpu_of_the_test
        .as_ref()
        .is_some_and(|gpu| try_set_up_demo(&mut game, GraphicsKind::Headless(gpu)));
    assert!(demo_set_up, "the demo is set up");

    let game_settings = game.settings;
    let world_state_game_at_the_start = switch_world_to_scene_of_game(&mut game.current_scene);
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test switches to the game scene"
    );
    let Some(world_state_game_at_the_start) = world_state_game_at_the_start else {
        return;
    };

    add_all_around_light_torch_and_their_walls_to_world(
        world_state_game_at_the_start,
        game_settings,
    );

    draw(&mut game, 1.0);

    let instance_list = match list {
        ListOfGameSceneOfTest::LightGlows => InstanceListOfTest {
            name: "light glows",
            instances: &game.renderer.light.glows,
        },
        ListOfGameSceneOfTest::LightTorches => InstanceListOfTest {
            name: "light torches",
            instances: &game.renderer.light.torches,
        },
        ListOfGameSceneOfTest::CompositeFrames => InstanceListOfTest {
            name: "composite frames",
            instances: &game.renderer.composite.frames,
        },
        ListOfGameSceneOfTest::OverlaySprites => InstanceListOfTest {
            name: "overlay sprites",
            instances: &game.renderer.overlay.sprites,
        },
    };
    expect_that_every_list_of_scene_recorded_instances("GAME", &[instance_list]);

    stop_logging();
}

#[test]
fn render_given_game_scene_with_all_around_light_torch_and_their_walls_when_frame_is_drawn_then_light_glows_list_records_instances()
 {
    expect_that_list_of_game_scene_recorded_instances(ListOfGameSceneOfTest::LightGlows);
}

#[test]
fn render_given_game_scene_with_all_around_light_torch_and_their_walls_when_frame_is_drawn_then_light_torches_list_records_instances()
 {
    expect_that_list_of_game_scene_recorded_instances(ListOfGameSceneOfTest::LightTorches);
}

#[test]
fn render_given_game_scene_with_all_around_light_torch_and_their_walls_when_frame_is_drawn_then_composite_frames_list_records_instances()
 {
    expect_that_list_of_game_scene_recorded_instances(ListOfGameSceneOfTest::CompositeFrames);
}

#[test]
fn render_given_game_scene_with_all_around_light_torch_and_their_walls_when_frame_is_drawn_then_overlay_sprites_list_records_instances()
 {
    expect_that_list_of_game_scene_recorded_instances(ListOfGameSceneOfTest::OverlaySprites);
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the test checks the wall picture in one place, as the Odin test does"
)]
fn render_given_wall_picture_on_gpu_shows_two_walls_when_walls_move_1_meter_down_then_wall_picture_changes_where_first_wall_moved()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    start_logging_of_test();

    let demo_set_up = gpu_of_the_test
        .as_ref()
        .is_some_and(|gpu| try_set_up_demo(&mut game, GraphicsKind::Headless(gpu)));
    assert!(demo_set_up, "the demo is set up");

    let game_settings = game.settings;
    let world_state_game = switch_world_to_scene_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world of the test switches to the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT: IVec2 = IVec2::new(meters(6.0), meters(5.4));
    const CURRENT_CENTER_OF_THE_TORCH: IVec2 = IVec2::new(meters(14.0), meters(5.4));
    let lights_and_walls = [
        LightAndWallOfTest {
            center: CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT,
            velocity: IVec2::new(game_settings.light_speed_slowest_meters_per_second, 0),
            size_of_the_wall: IVec2::new(game_settings.wall_length, game_settings.wall_thickness),
        },
        LightAndWallOfTest {
            center: CURRENT_CENTER_OF_THE_TORCH,
            velocity: IVec2::new(0, game_settings.light_speed_slowest_meters_per_second),
            size_of_the_wall: IVec2::new(game_settings.wall_thickness, game_settings.wall_length),
        },
    ];
    for light_and_wall in lights_and_walls {
        add_light_to_world(
            &mut world_state_game.lights,
            &mut world_state_game.light_count,
            light_and_wall.center,
            light_and_wall.velocity,
            game_settings.light_size,
        );

        const CURRENT_GAP_BETWEEN_THE_LIGHT_AND_ITS_WALL: i32 = meters(0.64);
        add_wall_to_world(
            &mut world_state_game.walls,
            &mut world_state_game.wall_count,
            IRect::new(
                light_and_wall.center.x - light_and_wall.size_of_the_wall.x / 2,
                light_and_wall.center.y
                    + game_settings.light_size / 2
                    + CURRENT_GAP_BETWEEN_THE_LIGHT_AND_ITS_WALL,
                light_and_wall.size_of_the_wall.x,
                light_and_wall.size_of_the_wall.y,
            ),
        );
    }

    draw(&mut game, 1.0);

    let size_of_the_cave = IVec2::new(CAVE_WIDTH_IN_PIXELS, CAVE_HEIGHT_IN_PIXELS);
    let snapshot_before_the_move = game
        .render_configuration
        .gpu_device
        .as_ref()
        .map(read_gpu_of_game)
        .zip(game.renderer.shadow.wall_picture_texture.as_ref())
        .and_then(|(gpu_device, wall_picture_texture)| {
            download_texture_into_a_snapshot(
                game.renderer.shadow.wall_picture_format,
                gpu_device,
                wall_picture_texture,
                size_of_the_cave,
            )
        });
    assert!(
        snapshot_before_the_move.is_some(),
        "the wall picture on the gpu before the walls moved is read back"
    );
    let Some(snapshot_before_the_move) = snapshot_before_the_move else {
        return;
    };

    let Some(world_state_game) = read_world_state_of_game(&mut game.current_scene) else {
        return;
    };
    for wall in world_state_game
        .walls
        .iter_mut()
        .take(world_state_game.wall_count)
    {
        const CURRENT_DISTANCE_THE_WALLS_MOVE: i32 = meters(1.0);
        wall.collider.y += CURRENT_DISTANCE_THE_WALLS_MOVE;
    }

    draw(&mut game, 1.0);

    let snapshot_after_the_move = game
        .render_configuration
        .gpu_device
        .as_ref()
        .map(read_gpu_of_game)
        .zip(game.renderer.shadow.wall_picture_texture.as_ref())
        .and_then(|(gpu_device, wall_picture_texture)| {
            download_texture_into_a_snapshot(
                game.renderer.shadow.wall_picture_format,
                gpu_device,
                wall_picture_texture,
                size_of_the_cave,
            )
        });
    assert!(
        snapshot_after_the_move.is_some(),
        "the wall picture on the gpu after the walls moved is read back"
    );
    let Some(snapshot_after_the_move) = snapshot_after_the_move else {
        return;
    };

    let Some(world_state_game) = read_world_state_of_game(&mut game.current_scene) else {
        return;
    };
    let rect_of_the_moved_wall = calculate_rect_of_wall_in_picture(
        read_collider_of_wall(world_state_game, 0),
        IVec2::new(CAVE_WIDTH_IN_PIXELS, CAVE_HEIGHT_IN_PIXELS),
        UNIT_OF_A_PIXEL,
    );
    let bytes_of_a_texel = game
        .renderer
        .shadow
        .wall_picture_format
        .block_copy_size(None)
        .and_then(|texel_size| usize::try_from(texel_size).ok())
        .unwrap_or(0);
    let the_picture_changed_where_the_wall_moved = is_any_texel_of_rect_changed_between_snapshots(
        &snapshot_after_the_move,
        &snapshot_before_the_move.pixels,
        rect_of_the_moved_wall,
        bytes_of_a_texel,
    );

    const EXPECTED_THE_PICTURE_CHANGED_WHERE_THE_WALL_MOVED: bool = true;
    assert_eq!(
        the_picture_changed_where_the_wall_moved, EXPECTED_THE_PICTURE_CHANGED_WHERE_THE_WALL_MOVED,
        "that the wall picture on the gpu changed at {rect_of_the_moved_wall:?}, where the first wall moved, should be {EXPECTED_THE_PICTURE_CHANGED_WHERE_THE_WALL_MOVED}, it is {the_picture_changed_where_the_wall_moved}"
    );

    stop_logging();
}

#[test]
fn render_given_all_around_light_with_wall_below_it_when_frame_is_drawn_then_floor_on_side_without_wall_is_lit()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    start_logging_of_test();

    let demo_set_up = gpu_of_the_test
        .as_ref()
        .is_some_and(|gpu| try_set_up_demo(&mut game, GraphicsKind::Headless(gpu)));
    assert!(demo_set_up, "the demo is set up");

    let game_settings = game.settings;
    let world_state_game = switch_world_to_scene_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world of the test switches to the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT: IVec2 = IVec2::new(meters(6.0), meters(5.4));
    add_light_to_world(
        &mut world_state_game.lights,
        &mut world_state_game.light_count,
        CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT,
        IVec2::new(game_settings.light_speed_slowest_meters_per_second, 0),
        game_settings.light_size,
    );

    const CURRENT_CENTER_OF_THE_TORCH: IVec2 = IVec2::new(meters(14.0), meters(5.4));
    add_light_to_world(
        &mut world_state_game.lights,
        &mut world_state_game.light_count,
        CURRENT_CENTER_OF_THE_TORCH,
        IVec2::new(0, game_settings.light_speed_slowest_meters_per_second),
        game_settings.light_size,
    );

    const CURRENT_GAP_BETWEEN_THE_LIGHT_AND_ITS_WALL: i32 = meters(0.02);
    add_wall_to_world(
        &mut world_state_game.walls,
        &mut world_state_game.wall_count,
        IRect::new(
            CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT.x - game_settings.wall_length / 2,
            CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT.y
                + game_settings.light_size / 2
                + CURRENT_GAP_BETWEEN_THE_LIGHT_AND_ITS_WALL,
            game_settings.wall_length,
            game_settings.wall_thickness,
        ),
    );

    const CURRENT_FRAMES_OF_THE_WORLD: usize = 1;
    let Some(snapshot) = draw_and_read_window_into_a_snapshot(
        &mut game,
        CURRENT_FRAMES_OF_THE_WORLD,
        "of the all around light, the torch and the wall",
    ) else {
        return;
    };

    let Some(world_state_game) = read_world_state_of_game(&mut game.current_scene) else {
        return;
    };
    let center_of_the_light = calculate_center_of_light_in_pixels(read_collider_of_light(
        world_state_game,
        CURRENT_ID_OF_THE_ALL_AROUND_LIGHT,
    ));
    let place_of_the_wall =
        convert_irect_to_frect(read_collider_of_wall(world_state_game, 0), UNIT_OF_A_PIXEL);
    let size_of_a_sample = calculate_length_in_pixels(CURRENT_SIZE_OF_A_SAMPLE);

    const CURRENT_DISTANCE_BEHIND_THE_WALL: i32 = meters(0.02);
    let distance_of_the_shadow_from_the_light = place_of_the_wall.y
        + place_of_the_wall.h
        + calculate_length_in_pixels(CURRENT_DISTANCE_BEHIND_THE_WALL)
        - center_of_the_light.y;
    let place_lit_by_the_light = FRect::new(
        center_of_the_light.x,
        center_of_the_light.y - distance_of_the_shadow_from_the_light - size_of_a_sample,
        size_of_a_sample,
        size_of_a_sample,
    );
    let the_floor_lit = is_place_of_world_different_from_background(
        game.camera,
        game.render_configuration.projection_size,
        &snapshot,
        place_lit_by_the_light,
    );

    const EXPECTED_THE_FLOOR_LIT: bool = true;
    assert_eq!(
        the_floor_lit, EXPECTED_THE_FLOOR_LIT,
        "that the floor at {place_lit_by_the_light:?}, as far from the all around light as the shadow but on the side without a wall, differs from the ambient floor should be {EXPECTED_THE_FLOOR_LIT}, it is {the_floor_lit}"
    );

    stop_logging();
}

/// The frames of the game scene with the all around light, the torch and their walls, read back,
/// with the colliders of the walls and the lights of the world.
#[derive(Clone, Debug)]
struct GameSceneDrawnFrameOfTest {
    drawn_frame: DrawnFrameOfTest,
    wall_colliders: Vec<IRect>,
    light_colliders: Vec<IRect>,
}

/// Sets the demo of the test up on the GPU, adds the all around light, the torch and their walls
/// to the game scene and draws frames of it.
#[must_use]
fn draw_game_scene_with_all_around_light_torch_and_their_walls_of_test()
-> Option<GameSceneDrawnFrameOfTest> {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    start_logging_of_test();

    let demo_set_up = gpu_of_the_test
        .as_ref()
        .is_some_and(|gpu| try_set_up_demo(&mut game, GraphicsKind::Headless(gpu)));
    assert!(demo_set_up, "the demo is set up");

    let game_settings = game.settings;
    let world_state_game_at_the_start = switch_world_to_scene_of_game(&mut game.current_scene);
    assert!(
        world_state_game_at_the_start.is_some(),
        "the world of the test switches to the game scene"
    );
    add_all_around_light_torch_and_their_walls_to_world(
        world_state_game_at_the_start?,
        game_settings,
    );

    let drawn_frame = draw_and_read_window_into_a_drawn_frame(&mut game, "of the game scene")?;

    let world_state_game = read_world_state_of_game(&mut game.current_scene)?;
    let wall_colliders: Vec<IRect> = world_state_game
        .walls
        .iter()
        .take(world_state_game.wall_count)
        .map(|wall| wall.collider)
        .collect();
    let light_colliders: Vec<IRect> = world_state_game
        .lights
        .iter()
        .take(world_state_game.light_count)
        .map(|light| light.collider)
        .collect();

    stop_logging();

    Some(GameSceneDrawnFrameOfTest {
        drawn_frame,
        wall_colliders,
        light_colliders,
    })
}

#[test]
fn render_given_game_scene_with_all_around_light_torch_and_their_walls_when_frames_are_drawn_then_game_scene_records_every_atlas_sprite()
 {
    let Some(game_scene) = draw_game_scene_with_all_around_light_torch_and_their_walls_of_test()
    else {
        return;
    };

    let drawn_frame = &game_scene.drawn_frame;
    expect_that_every_atlas_sprite_is_recorded(
        drawn_frame.layer_size,
        &ATLAS_SPRITE_KINDS,
        &[&drawn_frame.overlay_sprites, &drawn_frame.overlay_glyphs],
        "GAME",
    );
}

#[test]
fn render_given_game_scene_with_all_around_light_torch_and_their_walls_when_frames_are_drawn_then_every_atlas_sprite_reaches_screen()
 {
    let Some(game_scene) = draw_game_scene_with_all_around_light_torch_and_their_walls_of_test()
    else {
        return;
    };

    let drawn_frame = &game_scene.drawn_frame;
    expect_that_every_atlas_sprite_reached_pixels(
        drawn_frame.projection_size,
        drawn_frame.layer_size,
        &ATLAS_SPRITE_KINDS,
        &[&drawn_frame.overlay_sprites, &drawn_frame.overlay_glyphs],
        drawn_frame.camera,
        "GAME",
        &drawn_frame.snapshot,
    );
}

/// The output texture of a test without and with every atlas sprite drawn under a camera zoomed
/// 2 times, each at a place of its own, and the rect each sprite is expected in.
#[derive(Clone, Debug)]
struct AtlasSpritesUnderZoomedCameraOfTest {
    snapshot_without_the_sprites: Snapshot,
    snapshot_with_the_sprites: Snapshot,
    expected_rects: Vec<(AtlasSpriteKind, IRect)>,
    bytes_of_a_texel: usize,
}

/// A band just outside the expected rect of an atlas sprite.
#[derive(Clone, Copy, Debug)]
enum BandOfTest {
    Left,
    Right,
    Above,
    Below,
}

/// Sets the demo of the test up on the GPU under a camera zoomed 2 times, and reads the output
/// texture back without sprites and with every atlas sprite of `ATLAS_SPRITE_KINDS` drawn in one
/// frame, each at a place of its own, through the production draw functions.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "the test draws the atlas sprites in one place, as the Odin test does"
)]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "the places of the projection are whole pixels far below the size where f32 loses them"
)]
#[expect(
    clippy::suboptimal_flops,
    reason = "the expected places are computed as the Odin test computes them"
)]
fn draw_every_atlas_sprite_under_zoomed_camera_of_test()
-> Option<AtlasSpritesUnderZoomedCameraOfTest> {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    start_logging_of_test();

    let demo_set_up = gpu_of_the_test
        .as_ref()
        .is_some_and(|gpu| try_set_up_demo(&mut game, GraphicsKind::Headless(gpu)));
    assert!(demo_set_up, "the demo is set up");

    const CURRENT_CORNER_OF_THE_CAMERA_IN_PIXELS: IVec2 = IVec2::new(200, 100);
    const CURRENT_ZOOM_OF_THE_CAMERA: f32 = 2.0;
    game.camera = Camera2D::new(
        CURRENT_CORNER_OF_THE_CAMERA_IN_PIXELS,
        CURRENT_ZOOM_OF_THE_CAMERA,
    );
    clear_lists_of_renderer(
        &mut game.renderer.light.glows,
        &mut game.renderer.light.torches,
        &mut game.renderer.light.torch_beam_cosine,
        &mut game.renderer.composite.frames,
        &mut game.renderer.composite.pipeline,
        &mut game.renderer.overlay.sprites,
        &mut game.renderer.overlay.glyphs,
    );
    let layer_size = read_layer_size_of_atlases(game.renderer.atlases.as_ref());

    const CURRENT_ALPHA_OF_THE_FRAME: f32 = 1.0;
    scene_game_draw(
        &mut game.renderer.light.glows,
        &mut game.renderer.light.torches,
        &mut game.renderer.light.torch_beam_cosine,
        &mut game.renderer.composite.frames,
        &mut game.renderer.composite.pipeline,
        game.renderer.composite.ambient_light,
        &mut game.renderer.overlay.sprites,
        layer_size,
        &[],
        &[],
        0,
        CURRENT_ALPHA_OF_THE_FRAME,
        &[],
        game.render_configuration.scene_game_look,
        game.camera,
        game.render_configuration.projection_size,
    );
    let wall_pixels = std::mem::take(&mut game.renderer.shadow.wall_pixels);
    for _ in 0..CURRENT_FRAMES_BEFORE_THE_SNAPSHOT {
        scene_game_render_frame(
            &mut game.renderer,
            game.render_configuration
                .gpu_device
                .as_ref()
                .map(read_gpu_of_game),
            game.render_configuration.surface.as_ref(),
            game.render_configuration.output_clear_color,
            game.render_configuration.projection,
            game.render_configuration.shadow_direction_count,
            &wall_pixels,
            false,
            &[],
            game.camera,
        );
    }

    let snapshot_without_the_sprites = game
        .render_configuration
        .gpu_device
        .as_ref()
        .map(read_gpu_of_game)
        .zip(game.renderer.output_texture.as_ref())
        .and_then(|(gpu_device, output_texture)| {
            download_texture_into_a_snapshot(
                FRAME_FORMAT,
                gpu_device,
                output_texture,
                game.renderer.frame_size,
            )
        });
    assert!(
        snapshot_without_the_sprites.is_some(),
        "the output texture of the frame without the atlas sprites is read back"
    );
    let snapshot_without_the_sprites = snapshot_without_the_sprites?;

    let scale_to_the_output = Vec2::new(
        snapshot_without_the_sprites.size.x as f32
            / game.render_configuration.projection_size.x as f32,
        snapshot_without_the_sprites.size.y as f32
            / game.render_configuration.projection_size.y as f32,
    );

    const CURRENT_PLACE_OF_THE_FIRST_SPRITE: IVec2 = IVec2::new(meters(2.5), meters(1.5));
    const CURRENT_DISTANCE_BETWEEN_THE_SPRITES: i32 = meters(1.5);
    let mut expected_rects = Vec::new();
    for (place_of_the_sprite_among_every_sprite, atlas_sprite) in (0..).zip(ATLAS_SPRITE_KINDS) {
        let source = frame_of_sprite(atlas_sprite);
        let place_in_the_world = IVec2::new(
            CURRENT_PLACE_OF_THE_FIRST_SPRITE.x
                + place_of_the_sprite_among_every_sprite * CURRENT_DISTANCE_BETWEEN_THE_SPRITES,
            CURRENT_PLACE_OF_THE_FIRST_SPRITE.y,
        );
        let place_in_pixels = convert_irect_to_frect(
            IRect::new(
                place_in_the_world.x,
                place_in_the_world.y,
                source.w as i32 * UNIT_OF_A_PIXEL,
                source.h as i32 * UNIT_OF_A_PIXEL,
            ),
            UNIT_OF_A_PIXEL,
        );
        draw_texture_rec(
            &mut game.renderer.overlay.sprites,
            ATLAS_INDEX,
            layer_size,
            source,
            Vec2::new(place_in_pixels.x, place_in_pixels.y),
            NO_TINT_COLOR,
        );

        let left_on_the_screen = (place_in_the_world.x as f32 / UNIT_OF_A_PIXEL as f32
            - CURRENT_CORNER_OF_THE_CAMERA_IN_PIXELS.x as f32)
            * CURRENT_ZOOM_OF_THE_CAMERA;
        let top_on_the_screen = (place_in_the_world.y as f32 / UNIT_OF_A_PIXEL as f32
            - CURRENT_CORNER_OF_THE_CAMERA_IN_PIXELS.y as f32)
            * CURRENT_ZOOM_OF_THE_CAMERA;
        let first_on_the_output = IVec2::new(
            (left_on_the_screen * scale_to_the_output.x) as i32,
            (top_on_the_screen * scale_to_the_output.y) as i32,
        );
        let last_on_the_output = IVec2::new(
            ((left_on_the_screen + source.w * CURRENT_ZOOM_OF_THE_CAMERA) * scale_to_the_output.x)
                as i32,
            ((top_on_the_screen + source.h * CURRENT_ZOOM_OF_THE_CAMERA) * scale_to_the_output.y)
                as i32,
        );
        let expected_rect = IRect::new(
            first_on_the_output.x,
            first_on_the_output.y,
            last_on_the_output.x - first_on_the_output.x,
            last_on_the_output.y - first_on_the_output.y,
        );
        expected_rects.push((atlas_sprite, expected_rect));
    }

    scene_game_render_frame(
        &mut game.renderer,
        game.render_configuration
            .gpu_device
            .as_ref()
            .map(read_gpu_of_game),
        game.render_configuration.surface.as_ref(),
        game.render_configuration.output_clear_color,
        game.render_configuration.projection,
        game.render_configuration.shadow_direction_count,
        &wall_pixels,
        false,
        &[],
        game.camera,
    );
    game.renderer.shadow.wall_pixels = wall_pixels;
    let snapshot_with_the_sprites = game
        .render_configuration
        .gpu_device
        .as_ref()
        .map(read_gpu_of_game)
        .zip(game.renderer.output_texture.as_ref())
        .and_then(|(gpu_device, output_texture)| {
            download_texture_into_a_snapshot(
                FRAME_FORMAT,
                gpu_device,
                output_texture,
                game.renderer.frame_size,
            )
        });
    assert!(
        snapshot_with_the_sprites.is_some(),
        "the output texture of the frame with the atlas sprites is read back"
    );
    let snapshot_with_the_sprites = snapshot_with_the_sprites?;

    let bytes_of_a_texel = FRAME_FORMAT
        .block_copy_size(None)
        .and_then(|texel_size| usize::try_from(texel_size).ok())
        .unwrap_or(0);

    stop_logging();

    Some(AtlasSpritesUnderZoomedCameraOfTest {
        snapshot_without_the_sprites,
        snapshot_with_the_sprites,
        expected_rects,
        bytes_of_a_texel,
    })
}

/// Returns the expected rect of the atlas sprite on the output texture, or `None` when the test
/// did not draw the atlas sprite.
#[must_use]
fn read_expected_rect_of_atlas_sprite(
    atlas_sprites: &AtlasSpritesUnderZoomedCameraOfTest,
    atlas_sprite: AtlasSpriteKind,
) -> Option<IRect> {
    atlas_sprites
        .expected_rects
        .iter()
        .find_map(|&(atlas_sprite_drawn, expected_rect)| {
            (atlas_sprite_drawn == atlas_sprite).then_some(expected_rect)
        })
}

/// Returns the `band` just outside the expected rect of an atlas sprite, or `None` when the bands
/// around that rect do not lie inside the output texture.
#[must_use]
fn calculate_band_outside_expected_rect(
    expected_rect: IRect,
    band: BandOfTest,
    size_of_the_output: IVec2,
) -> Option<IRect> {
    const CURRENT_MARGIN_OUTSIDE_THE_SPRITE: i32 = 2;
    const CURRENT_THICKNESS_OF_A_BAND: i32 = 2;
    const CURRENT_REACH_OF_THE_BANDS: i32 =
        CURRENT_MARGIN_OUTSIDE_THE_SPRITE + CURRENT_THICKNESS_OF_A_BAND;
    let bands_inside_the_output = expected_rect.x - CURRENT_REACH_OF_THE_BANDS >= 0
        && expected_rect.y - CURRENT_REACH_OF_THE_BANDS >= 0
        && expected_rect.x + expected_rect.w + CURRENT_REACH_OF_THE_BANDS <= size_of_the_output.x
        && expected_rect.y + expected_rect.h + CURRENT_REACH_OF_THE_BANDS <= size_of_the_output.y;
    if !bands_inside_the_output {
        return None;
    }

    let band_outside_the_rect = match band {
        BandOfTest::Left => IRect::new(
            expected_rect.x - CURRENT_REACH_OF_THE_BANDS,
            expected_rect.y,
            CURRENT_THICKNESS_OF_A_BAND,
            expected_rect.h,
        ),
        BandOfTest::Right => IRect::new(
            expected_rect.x + expected_rect.w + CURRENT_MARGIN_OUTSIDE_THE_SPRITE,
            expected_rect.y,
            CURRENT_THICKNESS_OF_A_BAND,
            expected_rect.h,
        ),
        BandOfTest::Above => IRect::new(
            expected_rect.x,
            expected_rect.y - CURRENT_REACH_OF_THE_BANDS,
            expected_rect.w,
            CURRENT_THICKNESS_OF_A_BAND,
        ),
        BandOfTest::Below => IRect::new(
            expected_rect.x,
            expected_rect.y + expected_rect.h + CURRENT_MARGIN_OUTSIDE_THE_SPRITE,
            expected_rect.w,
            CURRENT_THICKNESS_OF_A_BAND,
        ),
    };

    Some(band_outside_the_rect)
}

/// Draws every atlas sprite of `ATLAS_SPRITE_KINDS` under a camera zoomed 2 times, and checks
/// that no atlas sprite changed the pixels of the output texture in the `band` just outside its
/// expected rect. An atlas sprite the test did not draw, or whose bands do not lie inside the
/// output texture, counts as one that reached the band.
fn expect_that_no_atlas_sprite_reaches_band_outside_its_expected_rect(band: BandOfTest) {
    let Some(atlas_sprites) = draw_every_atlas_sprite_under_zoomed_camera_of_test() else {
        return;
    };

    let size_of_the_output = atlas_sprites.snapshot_with_the_sprites.size;
    let mut sprites_that_reach_the_band = Vec::new();
    for atlas_sprite in ATLAS_SPRITE_KINDS {
        let band_outside_the_rect =
            read_expected_rect_of_atlas_sprite(&atlas_sprites, atlas_sprite).and_then(
                |expected_rect| {
                    calculate_band_outside_expected_rect(expected_rect, band, size_of_the_output)
                },
            );
        let atlas_sprite_reached_band = band_outside_the_rect.is_none_or(|band_outside_the_rect| {
            is_any_texel_of_rect_changed_between_snapshots(
                &atlas_sprites.snapshot_with_the_sprites,
                &atlas_sprites.snapshot_without_the_sprites.pixels,
                band_outside_the_rect,
                atlas_sprites.bytes_of_a_texel,
            )
        });
        if atlas_sprite_reached_band {
            sprites_that_reach_the_band.push(atlas_sprite);
        }
    }

    const EXPECTED_SPRITES_THAT_REACH_THE_BAND: [AtlasSpriteKind; 0] = [];
    assert_eq!(
        sprites_that_reach_the_band, EXPECTED_SPRITES_THAT_REACH_THE_BAND,
        "the sprites that changed the pixels of the output texture in the {band:?} band just outside their expected rect (or were not drawn, or whose bands lie outside the output texture) should be {EXPECTED_SPRITES_THAT_REACH_THE_BAND:?}, they are {sprites_that_reach_the_band:?}"
    );
}

#[test]
fn render_given_there_is_an_atlas_with_sprites_under_camera_zoomed_2_times_when_every_sprite_is_drawn_at_its_own_place_then_every_sprite_reaches_its_place()
 {
    let Some(atlas_sprites) = draw_every_atlas_sprite_under_zoomed_camera_of_test() else {
        return;
    };

    let mut sprites_that_miss_their_place = Vec::new();
    for atlas_sprite in ATLAS_SPRITE_KINDS {
        let atlas_sprite_reached_its_place =
            read_expected_rect_of_atlas_sprite(&atlas_sprites, atlas_sprite).is_some_and(
                |expected_rect| {
                    is_any_texel_of_rect_changed_between_snapshots(
                        &atlas_sprites.snapshot_with_the_sprites,
                        &atlas_sprites.snapshot_without_the_sprites.pixels,
                        expected_rect,
                        atlas_sprites.bytes_of_a_texel,
                    )
                },
            );
        if !atlas_sprite_reached_its_place {
            sprites_that_miss_their_place.push(atlas_sprite);
        }
    }

    const EXPECTED_SPRITES_THAT_MISS_THEIR_PLACE: [AtlasSpriteKind; 0] = [];
    assert_eq!(
        sprites_that_miss_their_place, EXPECTED_SPRITES_THAT_MISS_THEIR_PLACE,
        "the sprites that changed no pixels of the output texture inside their expected rect (or were not drawn) should be {EXPECTED_SPRITES_THAT_MISS_THEIR_PLACE:?}, they are {sprites_that_miss_their_place:?}"
    );
}

#[test]
fn render_given_there_is_an_atlas_with_sprites_under_camera_zoomed_2_times_when_every_sprite_is_drawn_at_its_own_place_then_no_sprite_reaches_band_outside_its_left_edge()
 {
    expect_that_no_atlas_sprite_reaches_band_outside_its_expected_rect(BandOfTest::Left);
}

#[test]
fn render_given_there_is_an_atlas_with_sprites_under_camera_zoomed_2_times_when_every_sprite_is_drawn_at_its_own_place_then_no_sprite_reaches_band_outside_its_top_edge()
 {
    expect_that_no_atlas_sprite_reaches_band_outside_its_expected_rect(BandOfTest::Above);
}

#[test]
fn render_given_there_is_an_atlas_with_sprites_under_camera_zoomed_2_times_when_every_sprite_is_drawn_at_its_own_place_then_no_sprite_reaches_band_outside_its_right_edge()
 {
    expect_that_no_atlas_sprite_reaches_band_outside_its_expected_rect(BandOfTest::Right);
}

#[test]
fn render_given_there_is_an_atlas_with_sprites_under_camera_zoomed_2_times_when_every_sprite_is_drawn_at_its_own_place_then_no_sprite_reaches_band_outside_its_bottom_edge()
 {
    expect_that_no_atlas_sprite_reaches_band_outside_its_expected_rect(BandOfTest::Below);
}

/// An entity the test adds to the game scene.
#[derive(Clone, Copy, Debug)]
enum EntityOfGameSceneOfTest {
    WallOfAllAroundLight,
    WallOfTorch,
    AllAroundLight,
    Torch,
}

/// Draws the game scene with the all around light, the torch and their walls, and checks that an
/// entity of the world reached the pixels.
fn expect_that_entity_of_game_scene_reaches_screen(entity: EntityOfGameSceneOfTest) {
    let Some(game_scene) = draw_game_scene_with_all_around_light_torch_and_their_walls_of_test()
    else {
        return;
    };

    let wall_collider = |wall_id: usize| {
        game_scene
            .wall_colliders
            .get(wall_id)
            .copied()
            .unwrap_or_default()
    };
    let light_collider = |light_id: usize| {
        game_scene
            .light_colliders
            .get(light_id)
            .copied()
            .unwrap_or_default()
    };
    let (wall_colliders, light_colliders) = match entity {
        EntityOfGameSceneOfTest::WallOfAllAroundLight => (vec![wall_collider(0)], Vec::new()),
        EntityOfGameSceneOfTest::WallOfTorch => (vec![wall_collider(1)], Vec::new()),
        EntityOfGameSceneOfTest::AllAroundLight => (
            Vec::new(),
            vec![light_collider(CURRENT_ID_OF_THE_ALL_AROUND_LIGHT)],
        ),
        EntityOfGameSceneOfTest::Torch => {
            (Vec::new(), vec![light_collider(CURRENT_ID_OF_THE_TORCH)])
        }
    };
    let drawn_frame = &game_scene.drawn_frame;
    expect_that_every_entity_of_world_reached_pixels(
        drawn_frame.camera,
        &wall_colliders,
        &light_colliders,
        &drawn_frame.snapshot,
        drawn_frame.projection_size,
    );
}

#[test]
fn render_given_game_scene_with_all_around_light_torch_and_their_walls_when_frames_are_drawn_then_wall_of_all_around_light_reaches_screen()
 {
    expect_that_entity_of_game_scene_reaches_screen(EntityOfGameSceneOfTest::WallOfAllAroundLight);
}

#[test]
fn render_given_game_scene_with_all_around_light_torch_and_their_walls_when_frames_are_drawn_then_wall_of_torch_reaches_screen()
 {
    expect_that_entity_of_game_scene_reaches_screen(EntityOfGameSceneOfTest::WallOfTorch);
}

#[test]
fn render_given_game_scene_with_all_around_light_torch_and_their_walls_when_frames_are_drawn_then_all_around_light_reaches_screen()
 {
    expect_that_entity_of_game_scene_reaches_screen(EntityOfGameSceneOfTest::AllAroundLight);
}

#[test]
fn render_given_game_scene_with_all_around_light_torch_and_their_walls_when_frames_are_drawn_then_torch_reaches_screen()
 {
    expect_that_entity_of_game_scene_reaches_screen(EntityOfGameSceneOfTest::Torch);
}

#[test]
fn render_given_game_scene_with_all_around_light_torch_and_their_walls_when_frames_are_drawn_then_every_overlay_sprite_lies_inside_window()
 {
    let Some(game_scene) = draw_game_scene_with_all_around_light_torch_and_their_walls_of_test()
    else {
        return;
    };

    let drawn_frame = &game_scene.drawn_frame;
    let _every_sprite_inside = expect_that_every_sprite_lies_inside_window(
        drawn_frame.projection_size,
        &list_instance_lists_of_overlay(&drawn_frame.overlay_sprites, &drawn_frame.overlay_glyphs),
        drawn_frame.camera,
        "GAME",
    );
}

#[test]
fn render_given_game_scene_with_all_around_light_torch_and_their_walls_when_frames_are_drawn_then_every_recorded_sprite_reaches_screen()
 {
    let Some(game_scene) = draw_game_scene_with_all_around_light_torch_and_their_walls_of_test()
    else {
        return;
    };

    let drawn_frame = &game_scene.drawn_frame;
    expect_that_every_sprite_of_scene_reached_pixels(
        drawn_frame.projection_size,
        &[
            &drawn_frame.light_glows,
            &drawn_frame.light_torches,
            &drawn_frame.overlay_sprites,
            &drawn_frame.overlay_glyphs,
        ],
        drawn_frame.camera,
        "GAME",
        &drawn_frame.snapshot,
    );
}

#[test]
#[expect(
    clippy::suboptimal_flops,
    reason = "the place of the far end is computed as the Odin test computes it"
)]
fn render_given_whole_cave_in_view_with_one_light_when_tall_right_edge_wall_is_added_then_far_end_of_wall_changes_frame()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    start_logging_of_test();

    let demo_set_up = gpu_of_the_test
        .as_ref()
        .is_some_and(|gpu| try_set_up_demo(&mut game, GraphicsKind::Headless(gpu)));
    assert!(demo_set_up, "the demo is set up");

    let game_settings = game.settings;
    let world_state_game = switch_world_to_scene_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world of the test switches to an empty game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const CURRENT_CENTER_OF_THE_LIGHT: IVec2 = IVec2::new(meters(38.4), meters(21.6));
    add_light_to_world(
        &mut world_state_game.lights,
        &mut world_state_game.light_count,
        CURRENT_CENTER_OF_THE_LIGHT,
        IVec2::new(game_settings.light_speed_slowest_meters_per_second, 0),
        game_settings.light_size,
    );

    const CURRENT_ZOOM_OF_THE_WHOLE_CAVE: f32 = 0.25;
    game.camera = Camera2D::new(IVec2::new(0, 0), CURRENT_ZOOM_OF_THE_WHOLE_CAVE);

    let Some(snapshot_without_the_wall) = draw_and_read_window_into_a_snapshot(
        &mut game,
        CURRENT_FRAMES_BEFORE_THE_SNAPSHOT,
        "without the right edge wall",
    ) else {
        return;
    };

    let Some(world_state_game) = read_world_state_of_game(&mut game.current_scene) else {
        return;
    };

    const CURRENT_RIGHT_EDGE_WALL: IRect = IRect {
        x: meters(76.48),
        y: meters(0.0),
        w: meters(0.32),
        h: meters(43.2),
    };
    add_wall_to_world(
        &mut world_state_game.walls,
        &mut world_state_game.wall_count,
        CURRENT_RIGHT_EDGE_WALL,
    );

    const CURRENT_FRAMES_WITH_THE_WALL: usize = 1;
    let Some(snapshot_with_the_wall) = draw_and_read_window_into_a_snapshot(
        &mut game,
        CURRENT_FRAMES_WITH_THE_WALL,
        "with the right edge wall",
    ) else {
        return;
    };

    let place_of_the_wall = convert_irect_to_frect(CURRENT_RIGHT_EDGE_WALL, UNIT_OF_A_PIXEL);

    const CURRENT_LENGTH_OF_AN_END_OF_THE_WALL: i32 = meters(1.0);
    let length_of_an_end = calculate_length_in_pixels(CURRENT_LENGTH_OF_AN_END_OF_THE_WALL);
    let place_of_the_far_end = FRect::new(
        place_of_the_wall.x,
        place_of_the_wall.y + place_of_the_wall.h - 2.0 * length_of_an_end,
        place_of_the_wall.w,
        length_of_an_end,
    );
    let the_far_end_changed = is_place_of_world_changed_between_snapshots(
        game.camera,
        game.render_configuration.projection_size,
        &snapshot_with_the_wall,
        &snapshot_without_the_wall.pixels,
        place_of_the_far_end,
    );

    const EXPECTED_THE_FAR_END_CHANGED: bool = true;
    assert_eq!(
        the_far_end_changed, EXPECTED_THE_FAR_END_CHANGED,
        "that the far end of the tall edge wall at {place_of_the_far_end:?} changes the frame against the same frame without the wall should be {EXPECTED_THE_FAR_END_CHANGED}, it is {the_far_end_changed}"
    );

    stop_logging();
}

#[test]
fn render_given_whole_cave_in_view_with_one_light_when_tall_right_edge_wall_is_added_then_near_end_of_wall_changes_frame()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    start_logging_of_test();

    let demo_set_up = gpu_of_the_test
        .as_ref()
        .is_some_and(|gpu| try_set_up_demo(&mut game, GraphicsKind::Headless(gpu)));
    assert!(demo_set_up, "the demo is set up");

    let game_settings = game.settings;
    let world_state_game = switch_world_to_scene_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world of the test switches to an empty game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const CURRENT_CENTER_OF_THE_LIGHT: IVec2 = IVec2::new(meters(38.4), meters(21.6));
    add_light_to_world(
        &mut world_state_game.lights,
        &mut world_state_game.light_count,
        CURRENT_CENTER_OF_THE_LIGHT,
        IVec2::new(game_settings.light_speed_slowest_meters_per_second, 0),
        game_settings.light_size,
    );

    const CURRENT_ZOOM_OF_THE_WHOLE_CAVE: f32 = 0.25;
    game.camera = Camera2D::new(IVec2::new(0, 0), CURRENT_ZOOM_OF_THE_WHOLE_CAVE);

    let Some(snapshot_without_the_wall) = draw_and_read_window_into_a_snapshot(
        &mut game,
        CURRENT_FRAMES_BEFORE_THE_SNAPSHOT,
        "without the right edge wall",
    ) else {
        return;
    };

    let Some(world_state_game) = read_world_state_of_game(&mut game.current_scene) else {
        return;
    };

    const CURRENT_RIGHT_EDGE_WALL: IRect = IRect {
        x: meters(76.48),
        y: meters(0.0),
        w: meters(0.32),
        h: meters(43.2),
    };
    add_wall_to_world(
        &mut world_state_game.walls,
        &mut world_state_game.wall_count,
        CURRENT_RIGHT_EDGE_WALL,
    );

    const CURRENT_FRAMES_WITH_THE_WALL: usize = 1;
    let Some(snapshot_with_the_wall) = draw_and_read_window_into_a_snapshot(
        &mut game,
        CURRENT_FRAMES_WITH_THE_WALL,
        "with the right edge wall",
    ) else {
        return;
    };

    let place_of_the_wall = convert_irect_to_frect(CURRENT_RIGHT_EDGE_WALL, UNIT_OF_A_PIXEL);

    const CURRENT_LENGTH_OF_AN_END_OF_THE_WALL: i32 = meters(1.0);
    let length_of_an_end = calculate_length_in_pixels(CURRENT_LENGTH_OF_AN_END_OF_THE_WALL);
    let place_of_the_near_end = FRect::new(
        place_of_the_wall.x,
        place_of_the_wall.y + length_of_an_end,
        place_of_the_wall.w,
        length_of_an_end,
    );
    let the_near_end_changed = is_place_of_world_changed_between_snapshots(
        game.camera,
        game.render_configuration.projection_size,
        &snapshot_with_the_wall,
        &snapshot_without_the_wall.pixels,
        place_of_the_near_end,
    );

    const EXPECTED_THE_NEAR_END_CHANGED: bool = true;
    assert_eq!(
        the_near_end_changed, EXPECTED_THE_NEAR_END_CHANGED,
        "that the near end of the tall edge wall at {place_of_the_near_end:?} changes the frame against the same frame without the wall should be {EXPECTED_THE_NEAR_END_CHANGED}, it is {the_near_end_changed}"
    );

    stop_logging();
}

#[test]
fn render_given_torch_beams_away_from_floor_behind_it_when_torch_is_turned_around_then_floor_behind_torch_changes()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    start_logging_of_test();

    let demo_set_up = gpu_of_the_test
        .as_ref()
        .is_some_and(|gpu| try_set_up_demo(&mut game, GraphicsKind::Headless(gpu)));
    assert!(demo_set_up, "the demo is set up");

    let game_settings = game.settings;
    let world_state_game = switch_world_to_scene_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world of the test switches to the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT: IVec2 = IVec2::new(meters(6.0), meters(5.4));
    add_light_to_world(
        &mut world_state_game.lights,
        &mut world_state_game.light_count,
        CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT,
        IVec2::new(game_settings.light_speed_slowest_meters_per_second, 0),
        game_settings.light_size,
    );

    const CURRENT_CENTER_OF_THE_TORCH: IVec2 = IVec2::new(meters(14.0), meters(5.4));
    add_light_to_world(
        &mut world_state_game.lights,
        &mut world_state_game.light_count,
        CURRENT_CENTER_OF_THE_TORCH,
        IVec2::new(0, game_settings.light_speed_slowest_meters_per_second),
        game_settings.light_size,
    );

    const CURRENT_GAP_BETWEEN_THE_LIGHT_AND_ITS_WALL: i32 = meters(0.02);
    add_wall_to_world(
        &mut world_state_game.walls,
        &mut world_state_game.wall_count,
        IRect::new(
            CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT.x - game_settings.wall_length / 2,
            CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT.y
                + game_settings.light_size / 2
                + CURRENT_GAP_BETWEEN_THE_LIGHT_AND_ITS_WALL,
            game_settings.wall_length,
            game_settings.wall_thickness,
        ),
    );

    let center_of_the_torch = calculate_center_of_light_in_pixels(read_collider_of_light(
        world_state_game,
        CURRENT_ID_OF_THE_TORCH,
    ));

    const CURRENT_DISTANCE_FROM_THE_TORCH: i32 = meters(0.4);
    let distance_from_the_torch = calculate_length_in_pixels(CURRENT_DISTANCE_FROM_THE_TORCH);
    let size_of_a_sample = calculate_length_in_pixels(CURRENT_SIZE_OF_A_SAMPLE);
    let place_behind_the_torch = FRect::new(
        center_of_the_torch.x,
        center_of_the_torch.y - distance_from_the_torch - size_of_a_sample,
        size_of_a_sample,
        size_of_a_sample,
    );

    const CURRENT_FRAMES_OF_THE_WORLD: usize = 1;
    let Some(snapshot_turned_away) = draw_and_read_window_into_a_snapshot(
        &mut game,
        CURRENT_FRAMES_OF_THE_WORLD,
        "before the change",
    ) else {
        return;
    };

    let Some(world_state_game) = read_world_state_of_game(&mut game.current_scene) else {
        return;
    };
    if let Some(torch) = world_state_game.lights.get_mut(CURRENT_ID_OF_THE_TORCH) {
        torch.velocity *= -1;
    }
    let Some(snapshot_turned_to_it) = draw_and_read_window_into_a_snapshot(
        &mut game,
        CURRENT_FRAMES_OF_THE_WORLD,
        "with the torch turned around",
    ) else {
        return;
    };

    let the_floor_changed = is_place_of_world_changed_between_snapshots(
        game.camera,
        game.render_configuration.projection_size,
        &snapshot_turned_away,
        &snapshot_turned_to_it.pixels,
        place_behind_the_torch,
    );

    const EXPECTED_THE_FLOOR_CHANGED: bool = true;
    assert_eq!(
        the_floor_changed, EXPECTED_THE_FLOOR_CHANGED,
        "that the floor at {place_behind_the_torch:?} behind the torch, inside its reach, differs from the same floor with the torch turned around to it should be {EXPECTED_THE_FLOOR_CHANGED}, it is {the_floor_changed}"
    );

    stop_logging();
}

#[test]
fn render_given_torch_beams_down_when_torch_is_turned_to_its_side_then_floor_beside_its_cone_changes()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    start_logging_of_test();

    let demo_set_up = gpu_of_the_test
        .as_ref()
        .is_some_and(|gpu| try_set_up_demo(&mut game, GraphicsKind::Headless(gpu)));
    assert!(demo_set_up, "the demo is set up");

    let game_settings = game.settings;
    let world_state_game = switch_world_to_scene_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world of the test switches to the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT: IVec2 = IVec2::new(meters(6.0), meters(5.4));
    add_light_to_world(
        &mut world_state_game.lights,
        &mut world_state_game.light_count,
        CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT,
        IVec2::new(game_settings.light_speed_slowest_meters_per_second, 0),
        game_settings.light_size,
    );

    const CURRENT_CENTER_OF_THE_TORCH: IVec2 = IVec2::new(meters(14.0), meters(5.4));
    add_light_to_world(
        &mut world_state_game.lights,
        &mut world_state_game.light_count,
        CURRENT_CENTER_OF_THE_TORCH,
        IVec2::new(0, game_settings.light_speed_slowest_meters_per_second),
        game_settings.light_size,
    );

    const CURRENT_GAP_BETWEEN_THE_LIGHT_AND_ITS_WALL: i32 = meters(0.02);
    add_wall_to_world(
        &mut world_state_game.walls,
        &mut world_state_game.wall_count,
        IRect::new(
            CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT.x - game_settings.wall_length / 2,
            CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT.y
                + game_settings.light_size / 2
                + CURRENT_GAP_BETWEEN_THE_LIGHT_AND_ITS_WALL,
            game_settings.wall_length,
            game_settings.wall_thickness,
        ),
    );

    let center_of_the_torch = calculate_center_of_light_in_pixels(read_collider_of_light(
        world_state_game,
        CURRENT_ID_OF_THE_TORCH,
    ));

    const CURRENT_DISTANCE_FROM_THE_TORCH: i32 = meters(0.4);
    let distance_from_the_torch = calculate_length_in_pixels(CURRENT_DISTANCE_FROM_THE_TORCH);
    let size_of_a_sample = calculate_length_in_pixels(CURRENT_SIZE_OF_A_SAMPLE);
    let place_beside_the_cone = FRect::new(
        center_of_the_torch.x + distance_from_the_torch,
        center_of_the_torch.y,
        size_of_a_sample,
        size_of_a_sample,
    );

    const CURRENT_FRAMES_OF_THE_WORLD: usize = 1;
    let Some(snapshot_beaming_down) = draw_and_read_window_into_a_snapshot(
        &mut game,
        CURRENT_FRAMES_OF_THE_WORLD,
        "before the change",
    ) else {
        return;
    };

    let Some(world_state_game) = read_world_state_of_game(&mut game.current_scene) else {
        return;
    };
    if let Some(torch) = world_state_game.lights.get_mut(CURRENT_ID_OF_THE_TORCH) {
        let velocity_of_the_torch = torch.velocity;
        torch.velocity = IVec2::new(velocity_of_the_torch.y, velocity_of_the_torch.x);
    }
    let Some(snapshot_beaming_aside) = draw_and_read_window_into_a_snapshot(
        &mut game,
        CURRENT_FRAMES_OF_THE_WORLD,
        "with the torch turned to its side",
    ) else {
        return;
    };

    let the_floor_changed = is_place_of_world_changed_between_snapshots(
        game.camera,
        game.render_configuration.projection_size,
        &snapshot_beaming_down,
        &snapshot_beaming_aside.pixels,
        place_beside_the_cone,
    );

    const EXPECTED_THE_FLOOR_CHANGED: bool = true;
    assert_eq!(
        the_floor_changed, EXPECTED_THE_FLOOR_CHANGED,
        "that the floor at {place_beside_the_cone:?} beside the cone of the torch, inside its reach, differs from the same floor with the torch turned to it should be {EXPECTED_THE_FLOOR_CHANGED}, it is {the_floor_changed}"
    );

    stop_logging();
}

#[test]
fn render_given_torch_beams_down_when_frame_is_drawn_then_floor_in_its_beam_differs_from_ambient_floor()
 {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    start_logging_of_test();

    let demo_set_up = gpu_of_the_test
        .as_ref()
        .is_some_and(|gpu| try_set_up_demo(&mut game, GraphicsKind::Headless(gpu)));
    assert!(demo_set_up, "the demo is set up");

    let game_settings = game.settings;
    let world_state_game = switch_world_to_scene_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world of the test switches to the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT: IVec2 = IVec2::new(meters(6.0), meters(5.4));
    add_light_to_world(
        &mut world_state_game.lights,
        &mut world_state_game.light_count,
        CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT,
        IVec2::new(game_settings.light_speed_slowest_meters_per_second, 0),
        game_settings.light_size,
    );

    const CURRENT_CENTER_OF_THE_TORCH: IVec2 = IVec2::new(meters(14.0), meters(5.4));
    add_light_to_world(
        &mut world_state_game.lights,
        &mut world_state_game.light_count,
        CURRENT_CENTER_OF_THE_TORCH,
        IVec2::new(0, game_settings.light_speed_slowest_meters_per_second),
        game_settings.light_size,
    );

    const CURRENT_GAP_BETWEEN_THE_LIGHT_AND_ITS_WALL: i32 = meters(0.02);
    add_wall_to_world(
        &mut world_state_game.walls,
        &mut world_state_game.wall_count,
        IRect::new(
            CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT.x - game_settings.wall_length / 2,
            CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT.y
                + game_settings.light_size / 2
                + CURRENT_GAP_BETWEEN_THE_LIGHT_AND_ITS_WALL,
            game_settings.wall_length,
            game_settings.wall_thickness,
        ),
    );

    const CURRENT_FRAMES_OF_THE_WORLD: usize = 1;
    let Some(snapshot) = draw_and_read_window_into_a_snapshot(
        &mut game,
        CURRENT_FRAMES_OF_THE_WORLD,
        "of the all around light, the torch and the wall",
    ) else {
        return;
    };

    let Some(world_state_game) = read_world_state_of_game(&mut game.current_scene) else {
        return;
    };
    let center_of_the_torch = calculate_center_of_light_in_pixels(read_collider_of_light(
        world_state_game,
        CURRENT_ID_OF_THE_TORCH,
    ));

    const CURRENT_DISTANCE_FROM_THE_TORCH: i32 = meters(0.4);
    let distance_from_the_torch = calculate_length_in_pixels(CURRENT_DISTANCE_FROM_THE_TORCH);
    let size_of_a_sample = calculate_length_in_pixels(CURRENT_SIZE_OF_A_SAMPLE);
    let place_in_the_beam = FRect::new(
        center_of_the_torch.x,
        center_of_the_torch.y + distance_from_the_torch,
        size_of_a_sample,
        size_of_a_sample,
    );
    let the_floor_lit = is_place_of_world_different_from_background(
        game.camera,
        game.render_configuration.projection_size,
        &snapshot,
        place_in_the_beam,
    );

    const EXPECTED_THE_FLOOR_LIT: bool = true;
    assert_eq!(
        the_floor_lit, EXPECTED_THE_FLOOR_LIT,
        "that the floor at {place_in_the_beam:?} in the beam of the torch differs from the ambient floor should be {EXPECTED_THE_FLOOR_LIT}, it is {the_floor_lit}"
    );

    stop_logging();
}

#[test]
fn render_given_wall_below_all_around_light_when_wall_is_removed_then_floor_behind_wall_changes() {
    let gpu_of_the_test = create_gpu_of_the_test();
    let mut game = GameInfo::new(describe_render_configuration());
    start_logging_of_test();

    let demo_set_up = gpu_of_the_test
        .as_ref()
        .is_some_and(|gpu| try_set_up_demo(&mut game, GraphicsKind::Headless(gpu)));
    assert!(demo_set_up, "the demo is set up");

    let game_settings = game.settings;
    let world_state_game = switch_world_to_scene_of_game(&mut game.current_scene);
    assert!(
        world_state_game.is_some(),
        "the world of the test switches to the game scene"
    );
    let Some(world_state_game) = world_state_game else {
        return;
    };

    const CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT: IVec2 = IVec2::new(meters(6.0), meters(5.4));
    add_light_to_world(
        &mut world_state_game.lights,
        &mut world_state_game.light_count,
        CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT,
        IVec2::new(game_settings.light_speed_slowest_meters_per_second, 0),
        game_settings.light_size,
    );

    const CURRENT_CENTER_OF_THE_TORCH: IVec2 = IVec2::new(meters(14.0), meters(5.4));
    add_light_to_world(
        &mut world_state_game.lights,
        &mut world_state_game.light_count,
        CURRENT_CENTER_OF_THE_TORCH,
        IVec2::new(0, game_settings.light_speed_slowest_meters_per_second),
        game_settings.light_size,
    );

    const CURRENT_GAP_BETWEEN_THE_LIGHT_AND_ITS_WALL: i32 = meters(0.02);
    add_wall_to_world(
        &mut world_state_game.walls,
        &mut world_state_game.wall_count,
        IRect::new(
            CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT.x - game_settings.wall_length / 2,
            CURRENT_CENTER_OF_THE_ALL_AROUND_LIGHT.y
                + game_settings.light_size / 2
                + CURRENT_GAP_BETWEEN_THE_LIGHT_AND_ITS_WALL,
            game_settings.wall_length,
            game_settings.wall_thickness,
        ),
    );

    let center_of_the_light = calculate_center_of_light_in_pixels(read_collider_of_light(
        world_state_game,
        CURRENT_ID_OF_THE_ALL_AROUND_LIGHT,
    ));
    let place_of_the_wall =
        convert_irect_to_frect(read_collider_of_wall(world_state_game, 0), UNIT_OF_A_PIXEL);
    let size_of_a_sample = calculate_length_in_pixels(CURRENT_SIZE_OF_A_SAMPLE);

    const CURRENT_DISTANCE_BEHIND_THE_WALL: i32 = meters(0.02);
    let place_in_the_shadow = FRect::new(
        center_of_the_light.x,
        place_of_the_wall.y
            + place_of_the_wall.h
            + calculate_length_in_pixels(CURRENT_DISTANCE_BEHIND_THE_WALL),
        size_of_a_sample,
        size_of_a_sample,
    );

    const CURRENT_FRAMES_OF_THE_WORLD: usize = 1;
    let Some(snapshot_with_the_wall) = draw_and_read_window_into_a_snapshot(
        &mut game,
        CURRENT_FRAMES_OF_THE_WORLD,
        "before the change",
    ) else {
        return;
    };

    let Some(world_state_game) = read_world_state_of_game(&mut game.current_scene) else {
        return;
    };
    world_state_game.wall_count = 0;
    let Some(snapshot_without_the_wall) = draw_and_read_window_into_a_snapshot(
        &mut game,
        CURRENT_FRAMES_OF_THE_WORLD,
        "without the wall",
    ) else {
        return;
    };

    let the_shadow_reached_the_pixels = is_place_of_world_changed_between_snapshots(
        game.camera,
        game.render_configuration.projection_size,
        &snapshot_with_the_wall,
        &snapshot_without_the_wall.pixels,
        place_in_the_shadow,
    );

    const EXPECTED_THE_SHADOW_REACHED_THE_PIXELS: bool = true;
    assert_eq!(
        the_shadow_reached_the_pixels, EXPECTED_THE_SHADOW_REACHED_THE_PIXELS,
        "that the floor at {place_in_the_shadow:?} behind the wall of the all around light, inside its reach, differs from the same floor without the wall should be {EXPECTED_THE_SHADOW_REACHED_THE_PIXELS}, it is {the_shadow_reached_the_pixels}"
    );

    stop_logging();
}

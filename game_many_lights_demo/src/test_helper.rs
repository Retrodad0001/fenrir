//! The helpers the tests of the demo share.

use fenrir_utils::graphics::{
    FRAME_FORMAT, NO_TINT_COLOR, SpriteInstance, create_sprite_instance_from_page,
};
use fenrir_utils::math::{calculate_center_frect, convert_irect_to_frect, get_world_to_screen_2d};
use fenrir_utils::test_helpers::{
    Snapshot, calculate_rect_in_image_by_rect_projection, download_texture_into_a_snapshot,
    is_any_pixel_rect_different_from_background_by_difference, read_pixel_image_by_place,
};
use fenrir_utils::types::{Camera2D, FRect, IRect};
use glam::{IVec2, Vec2};

use crate::atlas_generated::AtlasSpriteKind;
use crate::atlas_sprites_generated::frame_of_sprite;
use crate::core_entities::{Light, Wall};
use crate::core_game_info::GameInfo;
use crate::core_graphics::read_gpu_of_game;
use crate::core_input::{Input, InputCommand};
use crate::core_logging::start_logging;
use crate::core_rendering::calculate_reaches_of_lights;
use crate::core_rendering::{ATLAS_INDEX, UNIT_OF_A_PIXEL};
use crate::core_scenes::SceneKind;
use crate::scene_game::SceneGameSimulationState;
use crate::{GAME_VERSION, draw, update, update_controls_frame};

/// How much a channel of a pixel differs at least to count as a different pixel.
pub(crate) const CURRENT_DIFFERENCE_AT_LEAST: i32 = 8;
/// How many frames are drawn before a snapshot is read back.
pub(crate) const CURRENT_FRAMES_BEFORE_THE_SNAPSHOT: usize = 2;

/// A list of instances of a scene with the name the messages give it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct InstanceListOfTest<'a> {
    /// The name of the list.
    pub(crate) name: &'static str,
    /// The instances of the list.
    pub(crate) instances: &'a [SpriteInstance],
}

/// A sprite as the tests tell sprites apart: its rectangle of the atlas and its atlas layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SpriteOfTest {
    /// The texture rectangle of the sprite.
    pub(crate) uv_rect: [f32; 4],
    /// The atlas layer of the sprite.
    pub(crate) atlas_index: u32,
}

impl SpriteOfTest {
    /// Creates a sprite of a test.
    #[must_use]
    pub(crate) const fn new(uv_rect: [f32; 4], atlas_index: u32) -> Self {
        Self {
            uv_rect,
            atlas_index,
        }
    }
}

/// A sprite a scene recorded and whether it reached the pixels of the snapshot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SpriteRecordedOfTest {
    /// The sprite.
    pub(crate) sprite: SpriteOfTest,
    /// Whether the sprite reached the pixels at least once.
    pub(crate) reached: bool,
}

/// A light a test adds to a world and the wall the test adds below it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LightAndWallOfTest {
    /// The center of the light.
    pub(crate) center: IVec2,
    /// The velocity of the light.
    pub(crate) velocity: IVec2,
    /// The size of the wall below the light.
    pub(crate) size_of_the_wall: IVec2,
}

/// Adds a light of a size around a center with a velocity to the lights of a world, with the
/// reach of its light id.
pub(crate) fn add_light_to_world(
    lights: &mut [Light],
    light_count: &mut usize,
    center: IVec2,
    velocity: IVec2,
    light_size: i32,
) {
    let irect_light = IRect::new(
        center.x - light_size / 2,
        center.y - light_size / 2,
        light_size,
        light_size,
    );
    let reach = read_reach_of_light_id(*light_count);
    if let Some(light) = lights.get_mut(*light_count) {
        *light = Light::new(irect_light, velocity, reach);
    }
    *light_count += 1;
}

/// Returns how far the light of a light id reaches in pixels, or 0 for a light id without a
/// reach.
#[must_use]
pub(crate) fn read_reach_of_light_id(light_id: usize) -> i32 {
    calculate_reaches_of_lights()
        .get(light_id)
        .copied()
        .unwrap_or_default()
}

/// Adds a wall to the walls of a world.
pub(crate) fn add_wall_to_world(walls: &mut [Wall], wall_count: &mut usize, collider: IRect) {
    if let Some(wall) = walls.get_mut(*wall_count) {
        *wall = Wall::new(collider);
    }
    *wall_count += 1;
}

/// Builds the input of a frame with commands.
#[must_use]
pub(crate) fn build_input_with_commands(commands: &[InputCommand]) -> Input {
    let mut result = Input::new();
    result.commands.extend(commands.iter().copied());

    result
}

/// Returns the place an instance surely covers: its rectangle, or for a turned instance a square
/// around its center.
#[must_use]
#[expect(
    clippy::similar_names,
    reason = "the names of the Odin procedure: the size of the instance and the side of its center square"
)]
pub(crate) fn calculate_place_covered_by_instance(pos: Vec2, size: Vec2, rotation: f32) -> FRect {
    let frect = FRect::new(pos.x, pos.y, size.x, size.y);
    if rotation == 0.0 {
        return frect;
    }

    let center = calculate_center_frect(frect);
    let side = size.x.min(size.y) / 2.0;

    FRect::new(center.x - side / 2.0, center.y - side / 2.0, side, side)
}

/// Returns where a rectangle of the world lies on the screen under a camera.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "the places of the projection are whole pixels far below the size where f32 loses them"
)]
pub(crate) fn calculate_place_on_screen(frect_world: FRect, camera: Camera2D) -> FRect {
    let corner = get_world_to_screen_2d(
        IVec2::new(frect_world.x as i32, frect_world.y as i32),
        camera,
    );
    let corner_opposite = get_world_to_screen_2d(
        IVec2::new(
            (frect_world.x + frect_world.w) as i32,
            (frect_world.y + frect_world.h) as i32,
        ),
        camera,
    );

    FRect::new(
        corner.x as f32,
        corner.y as f32,
        (corner_opposite.x - corner.x) as f32,
        (corner_opposite.y - corner.y) as f32,
    )
}

/// Draws frames of the demo and reads the final frame texture back from the GPU, and checks with
/// the name of the frame that it was read back.
#[must_use]
pub(crate) fn draw_and_read_window_into_a_snapshot(
    game: &mut GameInfo<'_>,
    frame_count: usize,
    name_of_the_frame: &str,
) -> Option<Snapshot> {
    for _ in 0..frame_count {
        draw(game, 1.0);
    }

    let result = game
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
        result.is_some(),
        "the finished frame {name_of_the_frame} is read back"
    );

    result
}

/// Checks that every atlas sprite is recorded at least once in the lists and that a sprite of
/// every atlas sprite reached the pixels of the snapshot.
#[expect(
    clippy::float_cmp,
    reason = "as the Odin procedure, the texture rectangles of the same sprite frame are compared exactly"
)]
pub(crate) fn expect_that_every_atlas_sprite_reached_pixels(
    projection_size: IVec2,
    layer_size: IVec2,
    atlas_sprites: &[AtlasSpriteKind],
    instance_lists: &[&[SpriteInstance]],
    camera: Camera2D,
    scene_kind_name: &str,
    snapshot: &Snapshot,
) {
    let background = read_background_of_snapshot(snapshot);
    for atlas_sprite in atlas_sprites {
        let frame_of_the_sprite = frame_of_sprite(*atlas_sprite);
        let instance_of_the_frame = create_sprite_instance_from_page(
            frame_of_the_sprite,
            layer_size,
            FRect::new(0.0, 0.0, 0.0, 0.0),
            0.0,
            NO_TINT_COLOR,
            ATLAS_INDEX,
        );
        let mut instances_recorded = 0;
        let mut frame_reached = false;
        for instance_list in instance_lists {
            for instance in *instance_list {
                if instance.atlas_index != instance_of_the_frame.atlas_index
                    || instance.uv_rect != instance_of_the_frame.uv_rect
                {
                    continue;
                }

                instances_recorded += 1;
                if is_instance_on_snapshot(
                    snapshot,
                    instance.pos,
                    instance.size,
                    instance.rotation,
                    background,
                    projection_size,
                    camera,
                ) {
                    frame_reached = true;
                }
            }
        }

        const EXPECTED_INSTANCES_OF_THE_FRAME_AT_LEAST: usize = 1;
        assert!(
            instances_recorded >= EXPECTED_INSTANCES_OF_THE_FRAME_AT_LEAST,
            "the {scene_kind_name} should record at least {EXPECTED_INSTANCES_OF_THE_FRAME_AT_LEAST} sprite of the atlas sprite {atlas_sprite:?}, it recorded {instances_recorded}"
        );

        const EXPECTED_THE_FRAME_REACHED_THE_PIXELS: bool = true;
        assert_eq!(
            frame_reached, EXPECTED_THE_FRAME_REACHED_THE_PIXELS,
            "that a sprite of the atlas sprite {atlas_sprite:?} of the {scene_kind_name} reached the pixels should be {EXPECTED_THE_FRAME_REACHED_THE_PIXELS}, it is {frame_reached}"
        );
    }
}

/// Checks that every wall and every light of the world reached the pixels of the snapshot.
pub(crate) fn expect_that_every_entity_of_world_reached_pixels(
    camera: Camera2D,
    wall_colliders: &[IRect],
    light_colliders: &[IRect],
    snapshot: &Snapshot,
    projection_size: IVec2,
) {
    let background = read_background_of_snapshot(snapshot);
    for (wall_id, wall_collider) in wall_colliders.iter().enumerate() {
        let frect = convert_irect_to_frect(*wall_collider, UNIT_OF_A_PIXEL);
        let place_on_the_snapshot = is_place_on_snapshot(
            snapshot,
            calculate_place_on_screen(frect, camera),
            background,
            projection_size,
        );

        const EXPECTED_THE_WALL_REACHED_THE_PIXELS: bool = true;
        assert_eq!(
            place_on_the_snapshot, EXPECTED_THE_WALL_REACHED_THE_PIXELS,
            "that the wall {wall_id} of the world reached the pixels at {frect:?} should be {EXPECTED_THE_WALL_REACHED_THE_PIXELS}, it is {place_on_the_snapshot}"
        );
    }

    for (light_id, light_collider) in light_colliders.iter().enumerate() {
        let frect = convert_irect_to_frect(*light_collider, UNIT_OF_A_PIXEL);
        let place_on_the_snapshot = is_place_on_snapshot(
            snapshot,
            calculate_place_on_screen(frect, camera),
            background,
            projection_size,
        );

        const EXPECTED_THE_LIGHT_REACHED_THE_PIXELS: bool = true;
        assert_eq!(
            place_on_the_snapshot, EXPECTED_THE_LIGHT_REACHED_THE_PIXELS,
            "that the light {light_id} of the world reached the pixels at {frect:?} should be {EXPECTED_THE_LIGHT_REACHED_THE_PIXELS}, it is {place_on_the_snapshot}"
        );
    }
}

/// Checks that every list of a scene records at least one instance.
pub(crate) fn expect_that_every_list_of_scene_recorded_instances(
    scene_kind_name: &str,
    instance_lists: &[InstanceListOfTest<'_>],
) {
    for instance_list in instance_lists {
        const EXPECTED_INSTANCES_OF_THE_LIST_AT_LEAST: usize = 1;
        assert!(
            instance_list.instances.len() >= EXPECTED_INSTANCES_OF_THE_LIST_AT_LEAST,
            "the list {} of the {scene_kind_name} should record at least {EXPECTED_INSTANCES_OF_THE_LIST_AT_LEAST} instances, it records {}",
            instance_list.name,
            instance_list.instances.len()
        );
    }
}

/// Checks that every sprite of the lists lies inside the window under the camera.
///
/// Returns whether every sprite lies inside the window.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "the projection is far below the size where f32 loses whole pixels"
)]
pub(crate) fn expect_that_every_sprite_lies_inside_window(
    projection_size: IVec2,
    instance_lists: &[InstanceListOfTest<'_>],
    camera: Camera2D,
    scene_kind_name: &str,
) -> bool {
    let mut result = true;
    for instance_list in instance_lists {
        for instance in instance_list.instances {
            let frect = calculate_place_on_screen(
                calculate_place_covered_by_instance(instance.pos, instance.size, instance.rotation),
                camera,
            );
            let sprite_inside = frect.x >= 0.0
                && frect.y >= 0.0
                && frect.x + frect.w <= projection_size.x as f32
                && frect.y + frect.h <= projection_size.y as f32;

            const EXPECTED_THE_SPRITE_INSIDE: bool = true;
            assert_eq!(
                sprite_inside, EXPECTED_THE_SPRITE_INSIDE,
                "that the sprite of the list {} of the {scene_kind_name} at {frect:?} on the screen lies inside the window of {projection_size} under the camera {camera:?} should be {EXPECTED_THE_SPRITE_INSIDE}, it is {sprite_inside}",
                instance_list.name
            );
            if sprite_inside != EXPECTED_THE_SPRITE_INSIDE {
                result = false;
            }
        }
    }

    result
}

/// Checks that the lists of a scene record instances and that every sprite of them reached the
/// pixels of the snapshot at least once.
pub(crate) fn expect_that_every_sprite_of_scene_reached_pixels(
    projection_size: IVec2,
    instance_lists: &[&[SpriteInstance]],
    camera: Camera2D,
    scene_kind_name: &str,
    snapshot: &Snapshot,
) {
    let background = read_background_of_snapshot(snapshot);
    let mut instance_count = 0;
    let mut sprites_recorded: Vec<SpriteRecordedOfTest> = Vec::new();
    for instance_list in instance_lists {
        for instance in *instance_list {
            instance_count += 1;
            let sprite = SpriteOfTest::new(instance.uv_rect, instance.atlas_index);
            let sprite_index = sprites_recorded
                .iter()
                .position(|recorded| recorded.sprite == sprite)
                .unwrap_or_else(|| {
                    sprites_recorded.push(SpriteRecordedOfTest {
                        sprite,
                        reached: false,
                    });
                    sprites_recorded.len() - 1
                });

            if is_instance_on_snapshot(
                snapshot,
                instance.pos,
                instance.size,
                instance.rotation,
                background,
                projection_size,
                camera,
            ) && let Some(sprite_recorded) = sprites_recorded.get_mut(sprite_index)
            {
                sprite_recorded.reached = true;
            }
        }
    }

    assert!(
        instance_count > 0,
        "the {scene_kind_name} records instances to draw"
    );

    for sprite_recorded in &sprites_recorded {
        let reached = sprite_recorded.reached;

        const EXPECTED_THE_SPRITE_REACHED_THE_PIXELS: bool = true;
        assert_eq!(
            reached, EXPECTED_THE_SPRITE_REACHED_THE_PIXELS,
            "that the sprite of atlas layer {} at uv {:?} on the {scene_kind_name} reached the pixels at least once should be {EXPECTED_THE_SPRITE_REACHED_THE_PIXELS}, it is {reached}",
            sprite_recorded.sprite.atlas_index, sprite_recorded.sprite.uv_rect
        );
    }
}

/// Returns whether a byte of a rectangle of an image differs between two snapshots by at least
/// the difference.
#[must_use]
#[expect(
    clippy::cast_sign_loss,
    reason = "a rectangle of an image has no negative place or size"
)]
pub(crate) fn is_any_texel_of_rect_changed_between_snapshots(
    snapshot: &Snapshot,
    pixels_other: &[u8],
    rect_image: IRect,
    bytes_of_a_texel: usize,
) -> bool {
    for y in rect_image.y..rect_image.y + rect_image.h {
        let first = (y.max(0) as usize * snapshot.size.x.max(0) as usize
            + rect_image.x.max(0) as usize)
            * bytes_of_a_texel;
        let last = first + rect_image.w.max(0) as usize * bytes_of_a_texel;
        let (Some(bytes), Some(bytes_other)) = (
            snapshot.pixels.get(first..last),
            pixels_other.get(first..last),
        ) else {
            continue;
        };

        if bytes.iter().zip(bytes_other).any(|(byte, byte_other)| {
            (i32::from(*byte) - i32::from(*byte_other)).abs() >= CURRENT_DIFFERENCE_AT_LEAST
        }) {
            return true;
        }
    }

    false
}

/// Returns whether the place an instance surely covers on the screen holds a pixel that differs
/// from the background.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "the projection is far below the size where f32 loses whole pixels"
)]
pub(crate) fn is_instance_on_snapshot(
    snapshot: &Snapshot,
    pos: Vec2,
    size: Vec2,
    rotation: f32,
    background: [u8; 4],
    projection_size: IVec2,
    camera: Camera2D,
) -> bool {
    let frect = calculate_place_on_screen(
        calculate_place_covered_by_instance(pos, size, rotation),
        camera,
    );
    let frect_picture = FRect::new(0.0, 0.0, projection_size.x as f32, projection_size.y as f32);
    if !has_rect_intersection_float(frect, frect_picture) {
        return false;
    }

    is_place_on_snapshot(snapshot, frect, background, projection_size)
}

/// Returns whether a place of the projection holds a pixel that differs between two snapshots.
#[must_use]
pub(crate) fn is_place_changed_between_snapshots(
    snapshot: &Snapshot,
    pixels_other: &[u8],
    frect_place: FRect,
    projection_size: IVec2,
) -> bool {
    let irect =
        calculate_rect_in_image_by_rect_projection(frect_place, snapshot.size, projection_size);

    const CURRENT_BYTES_OF_A_WINDOW_PIXEL: usize = 4;
    is_any_texel_of_rect_changed_between_snapshots(
        snapshot,
        pixels_other,
        irect,
        CURRENT_BYTES_OF_A_WINDOW_PIXEL,
    )
}

/// Returns whether a place of the projection holds a pixel that differs from the background.
#[must_use]
pub(crate) fn is_place_on_snapshot(
    snapshot: &Snapshot,
    frect_place: FRect,
    background: [u8; 4],
    projection_size: IVec2,
) -> bool {
    let irect =
        calculate_rect_in_image_by_rect_projection(frect_place, snapshot.size, projection_size);

    is_any_pixel_rect_different_from_background_by_difference(
        &snapshot.pixels,
        snapshot.size,
        irect,
        background,
        CURRENT_DIFFERENCE_AT_LEAST,
    )
}

/// Returns the lists of the overlay with their names.
#[must_use]
pub(crate) const fn list_instance_lists_of_overlay<'a>(
    sprites: &'a [SpriteInstance],
    glyphs: &'a [SpriteInstance],
) -> [InstanceListOfTest<'a>; 2] {
    [
        InstanceListOfTest {
            name: "overlay sprites",
            instances: sprites,
        },
        InstanceListOfTest {
            name: "overlay glyphs",
            instances: glyphs,
        },
    ]
}

/// Returns the color of the bottom left corner of a snapshot, which is the background.
#[must_use]
pub(crate) fn read_background_of_snapshot(snapshot: &Snapshot) -> [u8; 4] {
    read_pixel_image_by_place(
        &snapshot.pixels,
        snapshot.size,
        IVec2::new(0, snapshot.size.y - 1),
    )
}

/// Returns the world of the game scene, or `None` when the demo shows another scene.
#[must_use]
pub(crate) fn read_world_state_of_game(
    scene_kind: &mut Option<SceneKind>,
) -> Option<&mut SceneGameSimulationState> {
    match scene_kind {
        Some(SceneKind::Game(scene_state)) => Some(&mut scene_state.world_state),
        Some(SceneKind::Startup(_)) | None => None,
    }
}

/// Puts lights into a world in place of the lights it holds, the first light with the id 0.
pub(crate) fn replace_lights_of_world(
    world_state: &mut SceneGameSimulationState,
    lights: &[Light],
) {
    let mut light_count = 0;
    for (light_of_the_world, light) in world_state.lights.iter_mut().zip(lights) {
        *light_of_the_world = *light;
        light_count += 1;
    }
    world_state.light_count = light_count;
}

/// Runs the controls of a frame and the update of the demo a number of times with the same
/// commands.
pub(crate) fn run_update_with_commands(
    game: &mut GameInfo<'_>,
    commands: &[InputCommand],
    frame_count: usize,
) {
    for _ in 0..frame_count {
        let mut frame_input = build_input_with_commands(commands);
        update_controls_frame(
            &mut game.renderer.world.target,
            &mut game.renderer.light.target,
            &mut game.renderer.output_texture,
            &mut game.renderer.frame_size,
            game.render_configuration
                .gpu_device
                .as_ref()
                .map(read_gpu_of_game),
            game.renderer.light.light_format,
            game.window_pixel_size,
            &frame_input,
        );
        update(game, &mut frame_input.commands);
    }
}

/// Starts the log of the tests.
pub(crate) fn start_logging_of_test() {
    const CURRENT_TITLE_OF_THE_TESTS: &str = "many_lights_demo_tests";
    start_logging(CURRENT_TITLE_OF_THE_TESTS, GAME_VERSION);
}

#[must_use]
fn has_rect_intersection_float(a: FRect, b: FRect) -> bool {
    if a.w < 0.0 || a.h < 0.0 || b.w < 0.0 || b.h < 0.0 {
        return false;
    }

    let horizontal_min = a.x.max(b.x);
    let horizontal_max = (a.x + a.w).min(b.x + b.w);
    let vertical_min = a.y.max(b.y);
    let vertical_max = (a.y + a.h).min(b.y + b.h);

    horizontal_max >= horizontal_min && vertical_max >= vertical_min
}

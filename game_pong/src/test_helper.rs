//! The helpers and the expected states the tests of pong share.

use std::collections::VecDeque;

use fenrir_utils::graphics::{
    FRAME_FORMAT, Gpu, NO_TINT_COLOR, SpriteInstance, create_sprite_instance_from_page,
};
use fenrir_utils::math::{METER, calculate_center_frect};
use fenrir_utils::physics::get_collision_rec;
use fenrir_utils::test_helpers::{
    Snapshot, calculate_rect_in_image_by_rect_projection, download_texture_into_a_snapshot,
    is_any_pixel_rect_different_from_background_by_difference,
    is_color_different_from_background_by_difference, read_pixel_image_by_place,
};
use fenrir_utils::types::{Camera2D, FRect, ICircle, IRect};
use glam::{IVec2, Vec2};

use crate::atlas_generated::AtlasSpriteKind;
use crate::atlas_sprites_generated::frame_of_sprite;
use crate::core_entities::{Ball, Paddle, PaddleHitKind, WallHitKind};
use crate::core_game_info::{GameInfo, GameStatusKind, ScorerKind};
use crate::core_game_settings::convert_meters_to_world_units as meters;
use crate::core_input::{Input, InputCommand};
use crate::core_rendering::{ATLAS_INDEX, calculate_place_on_screen};
use crate::core_scenes::SceneKind;
use crate::scene_game::{SceneGameSimulationState, SceneGameState};
use crate::scene_startup::SceneStartupState;
use crate::{MenuChoiceKind, read_menu_choice, update};

/// The title the log of the tests carries.
pub(crate) const TITLE_LOG_OF_THE_TESTS: &str = "PONG_tests";
/// How much a channel of a pixel differs at least to count as a different pixel.
pub(crate) const CURRENT_DIFFERENCE_AT_LEAST: i32 = 8;
/// The paddle of the ai at the start of a game.
pub(crate) const EXPECTED_AI_PADDLE_AT_START: Paddle = Paddle {
    collider: IRect {
        x: meters(18.28),
        y: meters(4.4),
        w: meters(0.32),
        h: 2 * METER,
    },
    collider_moved: IRect {
        x: meters(18.28),
        y: meters(4.4),
        w: meters(0.32),
        h: 2 * METER,
    },
    velocity: IVec2::new(0, 0),
    velocity_new: IVec2::new(0, 0),
    speed: meters(2.5),
    ramp_progress: 0,
    ramp_progress_new: 0,
    direction: 0,
};
/// The ball at the start of a game.
pub(crate) const EXPECTED_BALL_AT_START: Ball = Ball {
    collider: ICircle {
        center: IVec2::new(meters(9.6), meters(5.4)),
        radius: meters(0.16),
    },
    collider_moved: ICircle {
        center: IVec2::new(meters(9.6), meters(5.4)),
        radius: meters(0.16),
    },
    velocity: IVec2::new(5 * METER, meters(2.916_660_156_25)),
    velocity_new: IVec2::new(5 * METER, meters(2.916_660_156_25)),
    velocity_bounced: IVec2::new(5 * METER, meters(2.916_660_156_25)),
    current_speed: 5 * METER,
    paddle_hit: PaddleHitKind::None,
    wall_hit: WallHitKind::None,
};
/// The paddle of the player at the start of a game.
pub(crate) const EXPECTED_PLAYER_PADDLE_AT_START: Paddle = Paddle {
    collider: IRect {
        x: meters(0.6),
        y: meters(4.4),
        w: meters(0.32),
        h: 2 * METER,
    },
    collider_moved: IRect {
        x: meters(0.6),
        y: meters(4.4),
        w: meters(0.32),
        h: 2 * METER,
    },
    velocity: IVec2::new(0, 0),
    velocity_new: IVec2::new(0, 0),
    speed: 6 * METER,
    ramp_progress: 0,
    ramp_progress_new: 0,
    direction: 0,
};
/// The status of a game at the first level.
pub(crate) const EXPECTED_STATUS_AT_FIRST_LEVEL: GameStatusKind = GameStatusKind::Playing;
/// The goals of the ai at the first level.
pub(crate) const EXPECTED_GOALS_AI_AT_FIRST_LEVEL: i32 = 0;
/// The goals of the player at the first level.
pub(crate) const EXPECTED_GOALS_PLAYER_AT_FIRST_LEVEL: i32 = 0;
/// The scorer at the first level.
pub(crate) const EXPECTED_SCORER_AT_FIRST_LEVEL: ScorerKind = ScorerKind::None;
/// The first level.
pub(crate) const EXPECTED_LEVEL_AT_FIRST_LEVEL: i32 = 1;
/// The wins at the first level.
pub(crate) const EXPECTED_WINS_AT_FIRST_LEVEL: i32 = 0;

/// Builds the input of a frame with commands.
#[must_use]
pub(crate) fn build_input_frame(commands: &[InputCommand]) -> Input {
    let mut result = Input::new(VecDeque::new());
    result.commands.extend(commands.iter().copied());

    result
}

/// Returns where an instance at a position with a size lies on the screen under a camera.
#[must_use]
pub(crate) fn calculate_place_on_screen_of_instance(
    pos: Vec2,
    size: Vec2,
    camera: Camera2D,
) -> FRect {
    calculate_place_on_screen(FRect::new(pos.x, pos.y, size.x, size.y), camera)
}

/// Returns the pointer on the center of a menu item.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "a pointer of the projection is a whole pixel"
)]
pub(crate) fn calculate_pointer_on_menu_choice(
    places_menu_choices: &[FRect; 2],
    menu_choice_kind: MenuChoiceKind,
) -> IVec2 {
    let center_of_the_menu_choice =
        calculate_center_frect(*read_menu_choice(places_menu_choices, menu_choice_kind));

    IVec2::new(
        center_of_the_menu_choice.x as i32,
        center_of_the_menu_choice.y as i32,
    )
}

/// Returns how many instances are drawn from an atlas layer.
#[must_use]
pub(crate) fn count_sprites_of_atlas_layer(
    instances: &[SpriteInstance],
    atlas_index: u32,
) -> usize {
    instances
        .iter()
        .filter(|instance| instance.atlas_index == atlas_index)
        .count()
}

/// Returns how many instances of the lists are drawn from the frame of an atlas sprite.
#[must_use]
pub(crate) fn count_sprites_of_atlas_sprite(
    layer_size: IVec2,
    instance_lists: &[&[SpriteInstance]],
    atlas_sprite: AtlasSpriteKind,
) -> usize {
    let frame_of_the_sprite = frame_of_sprite(atlas_sprite);
    let instance_of_the_frame = create_sprite_instance_from_page(
        frame_of_the_sprite,
        layer_size,
        FRect::new(0.0, 0.0, 0.0, 0.0),
        0.0,
        NO_TINT_COLOR,
        ATLAS_INDEX,
    );
    let uv_frame = instance_of_the_frame.uv_rect;

    instance_lists
        .iter()
        .flat_map(|instances| instances.iter())
        .filter(|instance| {
            instance.atlas_index == instance_of_the_frame.atlas_index
                && instance.uv_rect[0] >= uv_frame[0]
                && instance.uv_rect[1] >= uv_frame[1]
                && instance.uv_rect[2] <= uv_frame[2]
                && instance.uv_rect[3] <= uv_frame[3]
        })
        .count()
}

/// Returns how many instances the lists drawn into the frame texture hold.
#[must_use]
pub(crate) const fn count_sprites_of_frame_texture(
    sprites: &[SpriteInstance],
    sprites_bloomed: &[SpriteInstance],
    waves: &[SpriteInstance],
    glyphs: &[SpriteInstance],
) -> usize {
    sprites.len() + sprites_bloomed.len() + waves.len() + glyphs.len()
}

/// Checks that a scene records at least one sprite and that every sprite reached the pixels of
/// the frame texture.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn expect_that_every_sprite_of_scene_reached_pixels(
    sprites: &[SpriteInstance],
    sprites_bloomed: &[SpriteInstance],
    waves: &[SpriteInstance],
    glyphs: &[SpriteInstance],
    camera: Camera2D,
    projection_size: IVec2,
    scene_kind_name: &str,
    snapshot_frame: &Snapshot,
) {
    let count_sprites = count_sprites_of_frame_texture(sprites, sprites_bloomed, waves, glyphs);
    assert!(
        count_sprites >= 1,
        "the {scene_kind_name} scene records at least one sprite on the frame texture, it recorded {count_sprites}"
    );

    let sprite_missing = find_sprite_missing_from_snapshot(
        sprites,
        sprites_bloomed,
        waves,
        glyphs,
        camera,
        projection_size,
        snapshot_frame,
    );
    let sprite_is_missing = sprite_missing.is_some();
    let sprite_missing = sprite_missing.unwrap_or_default();

    const EXPECTED_SPRITE_IS_MISSING: bool = false;
    assert_eq!(
        sprite_is_missing, EXPECTED_SPRITE_IS_MISSING,
        "that a sprite of the {scene_kind_name} scene is missing from the pixels should be {EXPECTED_SPRITE_IS_MISSING}, it is {sprite_is_missing} for the sprite at {} of {} by {}",
        sprite_missing.pos, sprite_missing.size.x, sprite_missing.size.y
    );
}

/// Returns the first instance of the lists that left no pixel on the snapshot, or `None` when
/// every one did.
#[must_use]
pub(crate) fn find_sprite_missing_from_snapshot(
    sprites: &[SpriteInstance],
    sprites_bloomed: &[SpriteInstance],
    waves: &[SpriteInstance],
    glyphs: &[SpriteInstance],
    camera: Camera2D,
    projection_size: IVec2,
    snapshot_frame: &Snapshot,
) -> Option<SpriteInstance> {
    let background = read_background_of_snapshot(snapshot_frame);
    [sprites, sprites_bloomed, waves, glyphs]
        .into_iter()
        .flat_map(|instances| instances.iter())
        .find(|instance| {
            !is_instance_on_snapshot(
                snapshot_frame,
                instance.pos,
                instance.size,
                background,
                camera,
                projection_size,
            )
        })
        .copied()
}

/// Returns whether every instance of the lists lies inside the window under the camera.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "the projection is far below the size where f32 loses whole pixels"
)]
pub(crate) fn is_every_sprite_inside_window(
    sprites: &[SpriteInstance],
    sprites_bloomed: &[SpriteInstance],
    waves: &[SpriteInstance],
    glyphs: &[SpriteInstance],
    camera: Camera2D,
    projection_size: IVec2,
) -> bool {
    [sprites, sprites_bloomed, waves, glyphs]
        .into_iter()
        .flat_map(|instances| instances.iter())
        .all(|instance| {
            let frect = calculate_place_on_screen_of_instance(instance.pos, instance.size, camera);
            frect.x >= 0.0
                && frect.y >= 0.0
                && frect.x + frect.w <= projection_size.x as f32
                && frect.y + frect.h <= projection_size.y as f32
        })
}

/// Returns whether an instance left a pixel that differs from the background on the snapshot.
#[must_use]
pub(crate) fn is_instance_on_snapshot(
    snapshot: &Snapshot,
    pos: Vec2,
    size: Vec2,
    background: [u8; 4],
    camera: Camera2D,
    projection_size: IVec2,
) -> bool {
    is_rect_projection_on_snapshot(
        snapshot,
        calculate_place_on_screen_of_instance(pos, size, camera),
        background,
        projection_size,
    )
}

/// Returns whether a rectangle of the projection holds a pixel that differs between two
/// snapshots.
#[must_use]
pub(crate) fn is_rect_different_between_snapshots(
    snapshot: &Snapshot,
    snapshot_other: &Snapshot,
    rect_projection: FRect,
    projection_size: IVec2,
) -> bool {
    is_rect_image_different_between_snapshots(
        snapshot,
        snapshot_other,
        calculate_rect_in_image_by_rect_projection(rect_projection, snapshot.size, projection_size),
    )
}

/// Returns whether a rectangle of the image holds a pixel that differs between two snapshots.
#[must_use]
pub(crate) fn is_rect_image_different_between_snapshots(
    snapshot: &Snapshot,
    snapshot_other: &Snapshot,
    rect_image: IRect,
) -> bool {
    let rect_of_the_image = IRect::new(0, 0, snapshot.size.x, snapshot.size.y);
    let snapshots_are_comparable = !snapshot.pixels.is_empty()
        && !snapshot_other.pixels.is_empty()
        && snapshot.size == snapshot_other.size
        && get_collision_rec(rect_image, rect_of_the_image) == rect_image;
    if !snapshots_are_comparable {
        return false;
    }

    for y in rect_image.y..rect_image.y + rect_image.h {
        for x in rect_image.x..rect_image.x + rect_image.w {
            let pixel =
                read_pixel_image_by_place(&snapshot.pixels, snapshot.size, IVec2::new(x, y));
            let pixel_other = read_pixel_image_by_place(
                &snapshot_other.pixels,
                snapshot_other.size,
                IVec2::new(x, y),
            );
            if is_color_different_from_background_by_difference(
                pixel,
                pixel_other,
                CURRENT_DIFFERENCE_AT_LEAST,
            ) {
                return true;
            }
        }
    }

    false
}

/// Returns whether a rectangle of the projection holds a pixel that differs from the background.
#[must_use]
pub(crate) fn is_rect_projection_on_snapshot(
    snapshot: &Snapshot,
    rect_projection: FRect,
    background: [u8; 4],
    projection_size: IVec2,
) -> bool {
    let rect_image =
        calculate_rect_in_image_by_rect_projection(rect_projection, snapshot.size, projection_size);

    is_any_pixel_rect_different_from_background_by_difference(
        &snapshot.pixels,
        snapshot.size,
        rect_image,
        background,
        CURRENT_DIFFERENCE_AT_LEAST,
    )
}

/// Returns the color of the top left corner of a snapshot, which is the background.
#[must_use]
pub(crate) fn read_background_of_snapshot(snapshot: &Snapshot) -> [u8; 4] {
    const CURRENT_CORNER_BACKGROUND: IVec2 = IVec2::new(0, 0);
    read_pixel_image_by_place(&snapshot.pixels, snapshot.size, CURRENT_CORNER_BACKGROUND)
}

/// Returns the state of the game scene, and checks with the message that the game shows it.
#[must_use]
pub(crate) fn read_scene_state_in_game_scene<'a>(
    scene_kind: &'a mut Option<SceneKind>,
    msg: &str,
) -> Option<&'a mut SceneGameState> {
    let result = match scene_kind {
        Some(SceneKind::Game(scene_state)) => Some(scene_state.as_mut()),
        Some(SceneKind::Startup(_)) | None => None,
    };
    assert!(result.is_some(), "{msg}");

    result
}

/// Returns the state of the startup scene, and checks with the message that the game shows it.
#[must_use]
pub(crate) fn read_scene_state_in_startup_scene<'a>(
    scene_kind: &'a mut Option<SceneKind>,
    msg: &str,
) -> Option<&'a mut SceneStartupState> {
    let result = match scene_kind {
        Some(SceneKind::Startup(scene_state)) => Some(scene_state.as_mut()),
        Some(SceneKind::Game(_)) | None => None,
    };
    assert!(result.is_some(), "{msg}");

    result
}

/// Reads the final frame texture back from the GPU, as the window shows it.
#[must_use]
pub(crate) fn read_snapshot_output(
    gpu_device: &Gpu,
    output_texture: Option<&wgpu::Texture>,
    frame_size: IVec2,
) -> Option<Snapshot> {
    download_texture_into_a_snapshot(FRAME_FORMAT, gpu_device, output_texture?, frame_size)
}

/// Returns the world of the game scene, and checks with the message that the game shows it.
#[must_use]
pub(crate) fn read_world_state_in_game_scene<'a>(
    scene_kind: &'a mut Option<SceneKind>,
    msg: &str,
) -> Option<&'a mut SceneGameSimulationState> {
    let result = read_world_state_of_game(scene_kind);
    assert!(result.is_some(), "{msg}");

    result
}

/// Returns the world of the game scene, or `None` when the game shows another scene.
#[must_use]
pub(crate) fn read_world_state_of_game(
    scene_kind: &mut Option<SceneKind>,
) -> Option<&mut SceneGameSimulationState> {
    match scene_kind {
        Some(SceneKind::Game(scene_state)) => Some(&mut scene_state.world_state),
        Some(SceneKind::Startup(_)) | None => None,
    }
}

/// Runs the update of the game a number of times with the same commands.
pub(crate) fn run_update_with_commands(
    game: &mut GameInfo<'_>,
    commands: &[InputCommand],
    total_times_update_should_run: u32,
) {
    for _ in 0..total_times_update_should_run {
        let input_frame = build_input_frame(commands);
        update(game, &input_frame.commands);
    }
}

/// Runs the update of the game once for the commands of every frame.
pub(crate) fn run_update_with_frames(game: &mut GameInfo<'_>, frames: &[&[InputCommand]]) {
    for commands in frames {
        let input_frame = build_input_frame(commands);
        update(game, &input_frame.commands);
    }
}

//! The cameras of the scenes: the camera that follows the player inside the level, and the
//! camera the debug view takes over.

use fenrir_utils::math::{
    METER, calculate_center_collider, calculate_screen_rect_in_world, get_screen_to_world_2d,
};
use fenrir_utils::types::{Camera2D, IRect};
use glam::IVec2;

use crate::core_rendering::PIXELS_PER_METER;
use crate::core_scenes::SceneKind;
use crate::scenes::read_world_state_of_game;
use crate::world_constants::TILE_SIZE;

/// The zoom of the camera of the game at the start.
pub(crate) const CAMERA_ZOOM_AT_THE_START: f32 = 1.2;
/// The zoom of the camera of the screens without a world.
pub(crate) const CAMERA_ZOOM_OF_THE_SCREEN: f32 = 1.0;

/// Returns the corner of a view that lies inside the level: a level smaller than the view is
/// centered in it, a larger one is not left. The top of the view that the HUD covers does not
/// count. Without a level, the corner stays.
#[must_use]
pub(crate) fn calculate_corner_of_view_inside_level(
    level_size: Option<IVec2>,
    corner: IVec2,
    view_size: IVec2,
    top_covered: i32,
) -> IVec2 {
    let Some(cells_of_the_level) = level_size else {
        return corner;
    };

    let size_of_the_level = IVec2::new(
        cells_of_the_level.x * TILE_SIZE / (METER / PIXELS_PER_METER),
        cells_of_the_level.y * TILE_SIZE / (METER / PIXELS_PER_METER),
    );
    let corner_of_the_area = IVec2::new(corner.x, corner.y + top_covered);
    let size_of_the_area = IVec2::new(view_size.x, view_size.y - top_covered);
    let calculate_axis =
        |size_of_the_level: i32, size_of_the_area: i32, corner_of_the_area: i32| {
            if size_of_the_level <= size_of_the_area {
                return (size_of_the_level - size_of_the_area) / 2;
            }

            corner_of_the_area.clamp(0, size_of_the_level - size_of_the_area)
        };
    let corner_inside = IVec2::new(
        calculate_axis(
            size_of_the_level.x,
            size_of_the_area.x,
            corner_of_the_area.x,
        ),
        calculate_axis(
            size_of_the_level.y,
            size_of_the_area.y,
            corner_of_the_area.y,
        ),
    );

    IVec2::new(corner_inside.x, corner_inside.y - top_covered)
}

/// Returns the height of the HUD in the world under a camera, or `None` for a camera without
/// zoom.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "the HUD is a few pixels high, as the Odin code converts it"
)]
pub(crate) fn calculate_height_of_hud_in_world(hud_height: f32, camera: Camera2D) -> Option<i32> {
    let top_of_the_hud = get_screen_to_world_2d(IVec2::new(0, 0), camera)?;
    let bottom_of_the_hud = get_screen_to_world_2d(IVec2::new(0, hud_height as i32), camera)?;

    Some(bottom_of_the_hud.y - top_of_the_hud.y)
}

/// Returns the camera after a tick of following the player: a tenth of the way to the camera
/// that centers the player inside the level, at least one pixel on each axis it has to move.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "the corners of the camera are whole pixels of the projection"
)]
pub(crate) fn determine_camera_based_on_player(
    level_size: IVec2,
    camera: Camera2D,
    collider_player: IRect,
    projection_size: IVec2,
    hud_height: f32,
) -> Camera2D {
    let view_rect = calculate_screen_rect_in_world(camera, projection_size);
    let top_covered = calculate_height_of_hud_in_world(hud_height, camera);
    let camera_that_centers_the_player = match (view_rect, top_covered) {
        (Some(view_rect), Some(top_covered)) => {
            let center_of_the_collider = calculate_center_collider(collider_player);
            let corner_of_the_view_inside_the_level = calculate_corner_of_view_inside_level(
                Some(level_size),
                IVec2::new(
                    center_of_the_collider.x / (METER / PIXELS_PER_METER) - view_rect.w / 2,
                    center_of_the_collider.y / (METER / PIXELS_PER_METER)
                        - i32::midpoint(view_rect.h, top_covered),
                ),
                IVec2::new(view_rect.w, view_rect.h),
                top_covered,
            );
            Camera2D::new(corner_of_the_view_inside_the_level, camera.zoom_factor)
        }
        (Some(_) | None, None) | (None, Some(_)) => camera,
    };

    let corner = camera.corner;
    let corner_that_centers_the_player = camera_that_centers_the_player.corner;
    let distance_to_follow = corner_that_centers_the_player - corner;

    const CAMERA_FOLLOW_SHARE_PER_TICK: f32 = 0.1;
    let step_of_the_follow = (distance_to_follow.as_vec2() * CAMERA_FOLLOW_SHARE_PER_TICK).round();
    let step_on_axis = |step: f32, distance: i32| {
        let step = step as i32;
        if step == 0 && distance != 0 {
            return if distance > 0 { 1 } else { -1 };
        }

        step
    };
    let step_of_the_follow = IVec2::new(
        step_on_axis(step_of_the_follow.x, distance_to_follow.x),
        step_on_axis(step_of_the_follow.y, distance_to_follow.y),
    );

    Camera2D::new(corner + step_of_the_follow, camera.zoom_factor)
}

/// Returns the camera of a scene: the camera of the game in the game scene, else the camera of
/// the screen.
#[must_use]
pub(crate) fn determine_scene_camera_based_on_scene_kind(
    camera: Camera2D,
    scene_kind: Option<&SceneKind>,
) -> Camera2D {
    if read_world_state_of_game(scene_kind).is_some() {
        return camera;
    }

    Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_OF_THE_SCREEN)
}

/// Returns the camera of the view: the debug camera while the debug interface shows, else the
/// camera of the scene.
#[must_use]
pub(crate) fn determine_view_camera_based_on_debug_info(
    debug_enabled: bool,
    debug_camera: Camera2D,
    camera: Camera2D,
    scene_kind: Option<&SceneKind>,
) -> Camera2D {
    if debug_enabled {
        return debug_camera;
    }

    determine_scene_camera_based_on_scene_kind(camera, scene_kind)
}

//! The debug interface of the game won scene: the panel of the entities and the panel of the
//! performance.

use crate::DebugInfo;
use crate::core_debug::{
    begin_entities_panel, begin_frame_of_debug_interface, draw_performance_panel,
    end_frame_of_debug_interface,
};
use crate::core_scenes::SceneKind;
use crate::scene_game_won::SceneGameWonState;
use crate::scenes::determine_scene_name_based_on_game_info;

/// Builds the frame of the debug interface of the game won scene: while the interface shows, the panel
/// of the entities and the panel of the performance.
pub(crate) fn scene_game_won_debug_draw(
    debug_info: &mut DebugInfo,
    debug_enabled: bool,
    scene_kind: Option<&SceneKind>,
    title: &str,
    nanoseconds_per_second: f32,
    color_component_max: f32,
) {
    let Some(context) = begin_frame_of_debug_interface(debug_info) else {
        return;
    };

    if debug_enabled {
        let _panel_open = begin_entities_panel(
            &context,
            debug_info.colliders_visible,
            &mut debug_info.collisions_toggle_clicked,
            title,
            |_| {},
        );
        draw_performance_panel(
            &context,
            &debug_info.frame_statistics,
            title,
            nanoseconds_per_second,
            color_component_max,
            determine_scene_name_based_on_game_info(scene_kind).unwrap_or_default(),
            size_of::<SceneGameWonState>(),
        );
    }

    end_frame_of_debug_interface(debug_info);
}

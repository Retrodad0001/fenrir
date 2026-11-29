//! The debug interface of the game scene: the panel of the entities, which shows the player, the
//! door and the enemies, and the panel of the performance.

use fenrir_utils::types::IRect;
use glam::IVec2;

use crate::DebugInfo;
use crate::core_debug::{
    begin_entities_panel, begin_frame_of_debug_interface, draw_performance_panel,
    end_frame_of_debug_interface, show_read_only_scalars,
};
use crate::core_entities::{Door, Enemy, EnemyKind, EnemyStateKind};
use crate::core_scenes::SceneKind;
use crate::scene_game::{SceneGameEvent, SceneGameState};
use crate::scenes::determine_scene_name_based_on_game_info;

/// Builds the frame of the debug interface of the game scene: while the interface shows, the
/// panel of the entities with the player, the door and the living enemies, and the panel of the
/// performance. The read-only fields of imgui are text fields of egui that cannot be changed.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn scene_game_debug_draw(
    debug_info: &mut DebugInfo,
    debug_enabled: bool,
    scene_kind: Option<&SceneKind>,
    player_collider: IRect,
    player_velocity: IVec2,
    player_max_speed: i32,
    door: Door,
    enemies: &[Enemy],
    capacity_of_the_events: usize,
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
            |ui| {
                let _player_shown = egui::CollapsingHeader::new("player")
                    .default_open(true)
                    .show(ui, |ui| {
                        show_read_only_scalars(
                            ui,
                            "player collider",
                            &convert_irect_to_scalars(player_collider),
                        );
                        show_read_only_scalars(
                            ui,
                            "player velocity",
                            &convert_ivec2_to_scalars(player_velocity),
                        );
                        show_read_only_scalars(
                            ui,
                            "player max speed",
                            &[i64::from(player_max_speed)],
                        );
                        show_read_only_scalars(
                            ui,
                            "door cell",
                            &convert_ivec2_to_scalars(door.cell),
                        );
                        let mut door_visible = door.visible;
                        let _door_visible = ui.add_enabled(
                            false,
                            egui::Checkbox::new(&mut door_visible, "door visible"),
                        );
                    });

                let _enemies_shown = egui::CollapsingHeader::new("enemies")
                    .default_open(true)
                    .show(ui, |ui| {
                        for (enemy_index, enemy) in enemies.iter().enumerate() {
                            if !enemy.alive {
                                continue;
                            }

                            show_read_only_scalars(
                                ui,
                                &format!("enemy {enemy_index} collider"),
                                &convert_irect_to_scalars(enemy.collider),
                            );
                            show_read_only_scalars(
                                ui,
                                &format!("enemy {enemy_index} state"),
                                &[calculate_number_of_enemy_state_kind(enemy.state_kind)],
                            );
                            show_read_only_scalars(
                                ui,
                                &format!("enemy {enemy_index} velocity"),
                                &convert_ivec2_to_scalars(enemy.velocity),
                            );
                            if enemy.kind == EnemyKind::Necromancer {
                                show_read_only_scalars(
                                    ui,
                                    &format!("enemy {enemy_index} ticks until the next bat"),
                                    &[i64::from(enemy.ticks_until_the_next_bat)],
                                );
                            }

                            show_read_only_scalars(
                                ui,
                                &format!("enemy {enemy_index} max speed"),
                                &[i64::from(enemy.max_speed)],
                            );
                        }
                    });
            },
        );
        draw_performance_panel(
            &context,
            &debug_info.frame_statistics,
            title,
            nanoseconds_per_second,
            color_component_max,
            determine_scene_name_based_on_game_info(scene_kind).unwrap_or_default(),
            size_of::<SceneGameState>() + capacity_of_the_events * size_of::<SceneGameEvent>(),
        );
    }

    end_frame_of_debug_interface(debug_info);
}

/// Returns the number imgui shows for a state of an enemy: its place in the enum.
#[must_use]
const fn calculate_number_of_enemy_state_kind(state_kind: EnemyStateKind) -> i64 {
    match state_kind {
        EnemyStateKind::Idle => 0,
        EnemyStateKind::Moving => 1,
    }
}

/// Returns the numbers of a rectangle in the order imgui shows them: x, y, w and h.
#[must_use]
fn convert_irect_to_scalars(irect: IRect) -> [i64; 4] {
    [
        i64::from(irect.x),
        i64::from(irect.y),
        i64::from(irect.w),
        i64::from(irect.h),
    ]
}

/// Returns the numbers of a vector in the order imgui shows them: x and y.
#[must_use]
fn convert_ivec2_to_scalars(ivec2: IVec2) -> [i64; 2] {
    [i64::from(ivec2.x), i64::from(ivec2.y)]
}

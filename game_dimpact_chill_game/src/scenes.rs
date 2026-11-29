//! Switches between the scenes, names them and reads the world of the game scene.

use crate::core_game_info::MusicRequestKind;
use crate::core_scenes::SceneKind;
use crate::scene_game::SceneGameSimulationState;
use crate::scene_game_won::SceneGameWonState;

/// Returns the name of a scene, or `None` without a scene.
#[must_use]
pub(crate) const fn determine_scene_name_based_on_game_info(
    scene_kind: Option<&SceneKind>,
) -> Option<&'static str> {
    match scene_kind {
        Some(SceneKind::Startup(_)) => Some("STARTUP"),
        Some(SceneKind::GameWon(_)) => Some("GAME_WON"),
        Some(SceneKind::Game(_)) => Some("GAME"),
        None => None,
    }
}

/// Returns the world of the game scene, or `None` in another scene.
#[must_use]
pub(crate) fn read_world_state_of_game(
    scene_kind: Option<&SceneKind>,
) -> Option<&SceneGameSimulationState> {
    let Some(SceneKind::Game(scene_state)) = scene_kind else {
        return None;
    };

    Some(&scene_state.world_state)
}

/// Returns the world of the game scene to change it, or `None` in another scene. The Odin
/// procedure returns a pointer, which reads and changes the world alike.
#[must_use]
#[expect(
    clippy::needless_pass_by_value,
    reason = "the scene is handed over as the Odin union of pointers is"
)]
pub(crate) fn read_world_state_of_game_mut(
    scene_kind: Option<&mut SceneKind>,
) -> Option<&mut SceneGameSimulationState> {
    let Some(SceneKind::Game(scene_state)) = scene_kind else {
        return None;
    };

    Some(&mut scene_state.world_state)
}

/// Switches to the startup scene with its menu, where no item is chosen, and stops the music.
pub(crate) fn return_to_menu_of_startup_scene(
    scene_kind: &mut Option<SceneKind>,
    menu_chosen: &mut bool,
    music_request: &mut MusicRequestKind,
) {
    switch_world_to_scene_of_startup(scene_kind);
    *menu_chosen = false;
    *music_request = MusicRequestKind::Stop;
}

/// Switches to a new game scene.
///
/// Returns the world of the new scene.
#[must_use]
pub(crate) fn switch_world_to_scene_of_game(
    scene_kind: &mut Option<SceneKind>,
) -> Option<&mut SceneGameSimulationState> {
    *scene_kind = Some(SceneKind::Game(Box::default()));

    read_world_state_of_game_mut(scene_kind.as_mut())
}

/// Switches to a new game won scene.
pub(crate) fn switch_world_to_scene_of_game_won(scene_kind: &mut Option<SceneKind>) {
    *scene_kind = Some(SceneKind::GameWon(Box::new(SceneGameWonState {})));
}

/// Switches to a new startup scene.
pub(crate) fn switch_world_to_scene_of_startup(scene_kind: &mut Option<SceneKind>) {
    *scene_kind = Some(SceneKind::Startup(Box::default()));
}

#[cfg(test)]
#[path = "scene_tests.rs"]
mod tests;

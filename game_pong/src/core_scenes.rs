//! The scenes of pong and what a scene asks of the game.

use crate::scene_game::SceneGameState;
use crate::scene_startup::SceneStartupState;

/// The scene pong shows, with its state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SceneKind {
    /// The startup scene with its menu.
    Startup(Box<SceneStartupState>),
    /// The game scene.
    Game(Box<SceneGameState>),
}

/// Which scene a tick was of: its kind and where its state lives, or none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SceneOfTickKind {
    /// No scene.
    #[default]
    None,
    /// The startup scene whose state lives at the address.
    Startup(usize),
    /// The game scene whose state lives at the address.
    Game(usize),
}

/// Returns which scene a scene is: its kind and where its state lives.
#[must_use]
pub(crate) fn determine_scene_of_tick_based_on_scene(
    scene_kind: Option<&SceneKind>,
) -> SceneOfTickKind {
    match scene_kind {
        None => SceneOfTickKind::None,
        Some(SceneKind::Startup(scene_state)) => {
            SceneOfTickKind::Startup(std::ptr::from_ref::<SceneStartupState>(scene_state).addr())
        }
        Some(SceneKind::Game(scene_state)) => {
            SceneOfTickKind::Game(std::ptr::from_ref::<SceneGameState>(scene_state).addr())
        }
    }
}

/// How far the collapse of the frame of a scene is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum CollapseKind {
    /// The frame does not collapse.
    #[default]
    None,
    /// The frame collapses.
    Running,
    /// The frame has collapsed.
    Ended,
}

/// What a scene asks of the game after a tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SceneRequestKind {
    /// Nothing.
    #[default]
    None,
    /// A new game from the first level.
    NewGame,
    /// The game quits.
    Quit,
}

#[cfg(test)]
#[path = "scene_tests.rs"]
mod tests;

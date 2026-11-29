//! The scenes of the demo.

use crate::scene_game::SceneGameState;
use crate::scene_startup::SceneStartupState;

/// The scene the demo shows, with its state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SceneKind {
    /// The startup scene with its start item.
    Startup(Box<SceneStartupState>),
    /// The game scene with its world of lights and walls.
    Game(Box<SceneGameState>),
}

#[cfg(test)]
#[path = "scene_tests.rs"]
mod tests;

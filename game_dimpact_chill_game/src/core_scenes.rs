//! The scenes of dimpact chill game, with their state.

use crate::scene_game::SceneGameState;
use crate::scene_game_won::SceneGameWonState;
use crate::scene_startup::SceneStartupState;

/// The scene the game shows, with its state.
#[derive(Debug)]
pub(crate) enum SceneKind {
    /// The startup scene with its menu and its parade.
    Startup(Box<SceneStartupState>),
    /// The scene after the last level is won.
    GameWon(Box<SceneGameWonState>),
    /// The game scene with its world.
    Game(Box<SceneGameState>),
}

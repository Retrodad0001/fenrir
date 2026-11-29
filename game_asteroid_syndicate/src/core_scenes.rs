//! The scenes of asteroid syndicate.

use crate::scene_play::ScenePlayState;

/// The scene asteroid syndicate shows, with its state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SceneKind {
    /// The main menu, which has no state: its one menu item, start, is always the marked one.
    MainMenu,
    /// The play scene.
    Play(Box<ScenePlayState>),
}

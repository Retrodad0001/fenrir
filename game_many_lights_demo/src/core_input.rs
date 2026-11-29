//! The commands the player gives the demo in a frame.

use std::collections::VecDeque;

/// The commands of one frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Input {
    /// The commands in the order they were given.
    pub(crate) commands: VecDeque<InputCommand>,
}

impl Input {
    /// Creates the input of a frame without commands.
    #[must_use]
    pub(crate) const fn new() -> Self {
        Self {
            commands: VecDeque::new(),
        }
    }
}

/// A command the player gives the demo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InputCommand {
    /// The pause key is pressed.
    RequestPauseOnOff,
    /// The escape key is pressed.
    QuitRequested,
    /// A key that chooses the start item is pressed in the startup scene.
    SceneStartupStartMenuChosen,
    /// The pointer is on the start item of the startup scene.
    SceneStartupStartMenuPointed,
    /// The start item of the startup scene is clicked.
    SceneStartupStartMenuSelected,
    /// The player closed the window.
    RequestCloseWindow,
    /// The window changed its size in pixels.
    WindowResized,
}

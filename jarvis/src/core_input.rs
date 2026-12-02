//! The commands the player gives jarvis in a frame.

use std::collections::VecDeque;

/// The commands of one frame.
#[derive(Debug, Default)]
pub(crate) struct Input {
    /// The commands in the order they were given.
    pub(crate) commands: VecDeque<InputCommand>,
    /// Whether the window is minimized: the frame is not drawn then.
    pub(crate) window_minimized: bool,
}

impl Input {
    /// Creates the input of a frame without commands.
    #[must_use]
    pub(crate) const fn new() -> Self {
        Self {
            commands: VecDeque::new(),
            window_minimized: false,
        }
    }
}

/// A command the player gives jarvis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InputCommand {
    /// The player pressed escape to quit.
    QuitRequested,
    /// The player closed the window.
    RequestCloseWindow,
}

//! The commands the player gives asteroid syndicate in a frame, and the events of the window they
//! come from.

use std::collections::VecDeque;
use std::time::Duration;

use glam::Vec2;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::platform::pump_events::{EventLoopExtPumpEvents, PumpStatus};
use winit::window::WindowId;

/// The commands of one frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Input {
    /// The commands in the order they were given.
    pub(crate) commands: VecDeque<InputCommand>,
}

impl Input {
    /// Creates the input of a frame with its commands.
    #[must_use]
    pub(crate) const fn new(commands: VecDeque<InputCommand>) -> Self {
        Self { commands }
    }
}

/// A command the player gives asteroid syndicate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InputCommand {
    /// A key that chooses the marked menu item is pressed.
    KeyChoose,
    /// The escape key is pressed.
    KeyBack,
    /// The pointer is on start in the main menu.
    SceneMainMenuStartPointed,
    /// Start is clicked in the main menu.
    SceneMainMenuStartSelected,
    /// The player closed the window.
    RequestCloseWindow,
    /// The pause key is pressed in the play scene.
    RequestPauseOnOff,
    /// The window changed its size in pixels.
    WindowResized,
}

/// The events winit hands over while its events are pumped, and the pointer over the window,
/// which SDL kept for the Odin version.
#[derive(Debug, Default)]
pub(crate) struct WindowEvents {
    /// The events of the window since the events were last pumped.
    pub(crate) events: Vec<WindowEvent>,
    /// Where the pointer is in the window in pixels, or `None` when the window does not have the
    /// pointer.
    pub(crate) pointer: Option<Vec2>,
}

impl ApplicationHandler for WindowEvents {
    fn resumed(&mut self, _event_loop: &ActiveEventLoop) {}

    fn window_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        self.events.push(event);
    }
}

/// Hands the events that winit holds to an application, such as the window events, without
/// waiting for new ones.
///
/// Returns `false` when winit stopped.
#[must_use]
pub(crate) fn pump_events_of_window(
    event_loop: &mut EventLoop<()>,
    application: &mut impl ApplicationHandler,
) -> bool {
    let status = event_loop.pump_app_events(Some(Duration::ZERO), application);

    matches!(status, PumpStatus::Continue)
}

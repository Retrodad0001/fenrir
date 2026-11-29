//! The commands the player gives the game in a frame, and the events of the window they come
//! from.

use std::collections::VecDeque;
use std::time::Duration;

use glam::Vec2;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::KeyCode;
use winit::platform::pump_events::{EventLoopExtPumpEvents, PumpStatus};
use winit::window::WindowId;

/// How many input commands there are.
pub(crate) const INPUT_COMMAND_COUNT: usize = 28;
/// Every input command, in the order of the enum.
pub(crate) const INPUT_COMMANDS: [InputCommand; INPUT_COMMAND_COUNT] = [
    InputCommand::KeyChoose,
    InputCommand::KeySelectUp,
    InputCommand::KeySelectDown,
    InputCommand::KeyMoveUp,
    InputCommand::KeyMoveDown,
    InputCommand::KeyMoveLeft,
    InputCommand::KeyMoveRight,
    InputCommand::KeyDropBomb,
    InputCommand::RequestPauseOnOff,
    InputCommand::QuitRequested,
    InputCommand::RequestDebugOnOff,
    InputCommand::DebugMouseZoomIn,
    InputCommand::DebugMouseZoomOut,
    InputCommand::DebugMouseDrag,
    InputCommand::DebugToggleCollisionsOnOff,
    InputCommand::RequestCloseWindow,
    InputCommand::WindowResized,
    InputCommand::SceneStartupStartGameChoicePointed,
    InputCommand::SceneStartupStartGameChoiceSelected,
    InputCommand::SceneStartupQuitGameChoicePointed,
    InputCommand::SceneStartupQuitGameChoiceSelected,
    InputCommand::SceneGameQuitYesChoicePointed,
    InputCommand::SceneGameQuitYesChoiceSelected,
    InputCommand::SceneGameQuitContinueChoicePointed,
    InputCommand::SceneGameQuitContinueChoiceSelected,
    InputCommand::SceneGameNextLevelButtonSelected,
    InputCommand::SceneGameRestartButtonSelected,
    InputCommand::SceneGameWonGoToMenuButtonSelected,
];

/// The commands of a frame or of a tick.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Input {
    /// The commands in the order they were given.
    pub(crate) commands: VecDeque<InputCommand>,
}

impl Input {
    /// Creates an input without commands, with room for one of each command.
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            commands: VecDeque::with_capacity(INPUT_COMMAND_COUNT),
        }
    }
}

/// A command the player gives the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InputCommand {
    /// A key that chooses is pressed.
    KeyChoose,
    /// The up key is pressed.
    KeySelectUp,
    /// The down key is pressed.
    KeySelectDown,
    /// The up key is held.
    KeyMoveUp,
    /// The down key is held.
    KeyMoveDown,
    /// The left key is held.
    KeyMoveLeft,
    /// The right key is held.
    KeyMoveRight,
    /// The key that drops a bomb is pressed.
    KeyDropBomb,
    /// The pause key is pressed.
    RequestPauseOnOff,
    /// The escape key is pressed.
    QuitRequested,
    /// The key of the debug interface is pressed.
    RequestDebugOnOff,
    /// The mouse wheel zooms the debug camera in.
    DebugMouseZoomIn,
    /// The mouse wheel zooms the debug camera out.
    DebugMouseZoomOut,
    /// The debug camera is dragged with the mouse.
    DebugMouseDrag,
    /// The colliders of the debug interface are switched on or off.
    DebugToggleCollisionsOnOff,
    /// The player closed the window.
    RequestCloseWindow,
    /// The window changed its size.
    WindowResized,
    /// The pointer is on start game in the startup scene.
    SceneStartupStartGameChoicePointed,
    /// Start game is clicked in the startup scene.
    SceneStartupStartGameChoiceSelected,
    /// The pointer is on quit in the startup scene.
    SceneStartupQuitGameChoicePointed,
    /// Quit is clicked in the startup scene.
    SceneStartupQuitGameChoiceSelected,
    /// The pointer is on yes in the quit question.
    SceneGameQuitYesChoicePointed,
    /// Yes is clicked in the quit question.
    SceneGameQuitYesChoiceSelected,
    /// The pointer is on continue in the quit question.
    SceneGameQuitContinueChoicePointed,
    /// Continue is clicked in the quit question.
    SceneGameQuitContinueChoiceSelected,
    /// The next level button is clicked.
    SceneGameNextLevelButtonSelected,
    /// The restart button is clicked.
    SceneGameRestartButtonSelected,
    /// The go to menu button is clicked in the game won scene.
    SceneGameWonGoToMenuButtonSelected,
}

/// The mouse buttons the game reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MouseButtonKind {
    /// The left mouse button.
    Left,
    /// Any other mouse button.
    Other,
}

/// An event of the window as the debug interface and the held keys and buttons read it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum InputEvent {
    /// A key went down, or repeats while it is held.
    KeyDown {
        /// The key.
        key: KeyCode,
        /// Whether the key was already held, as SDL marks a repeat.
        repeat: bool,
    },
    /// A key went up.
    KeyUp {
        /// The key.
        key: KeyCode,
    },
    /// A mouse button went down.
    MouseButtonDown {
        /// The button.
        button: MouseButtonKind,
    },
    /// A mouse button went up.
    MouseButtonUp {
        /// The button.
        button: MouseButtonKind,
    },
    /// The pointer moved over the window.
    PointerMoved {
        /// Where the pointer is in the window, in physical pixels.
        position: Vec2,
    },
    /// The pointer left the window.
    PointerLeft,
    /// The mouse wheel turned.
    MouseWheel {
        /// The notches the wheel turned, away from the player above 0.
        notches: f32,
    },
}

/// What the keyboard and the mouse hold between the events of the window, as the keyboard state
/// and the mouse state SDL keeps.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct InputDevices {
    /// The keys that are held.
    pub(crate) keys_held: Vec<KeyCode>,
    /// Where the pointer is in the window in physical pixels, or `None` when the window has no
    /// mouse focus.
    pub(crate) pointer: Option<Vec2>,
    /// Whether the left mouse button is held.
    pub(crate) left_button_held: bool,
    /// The part of a notch the wheel turned that is not yet a whole notch, as the residual
    /// scroll SDL keeps.
    pub(crate) residual_wheel_notches: f32,
}

/// Adds the turn of the wheel of an event to the part of a notch left from the events before it,
/// and returns the whole notches the sum holds, as `integer_y` of the wheel event of SDL, which
/// is accumulated to whole notches. What is left after the whole notches stays for the next
/// event.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "the whole notches of one event are a small number, as SDL converts them"
)]
pub(crate) fn accumulate_whole_notches_of_wheel(devices: &mut InputDevices, notches: f32) -> i32 {
    let accumulated = devices.residual_wheel_notches + notches;
    let whole_notches = accumulated.trunc();
    devices.residual_wheel_notches = accumulated - whole_notches;

    whole_notches as i32
}

/// Keeps what the keyboard and the mouse hold up to date with an event of the window.
pub(crate) fn update_input_devices_with_event(devices: &mut InputDevices, event: InputEvent) {
    match event {
        InputEvent::KeyDown { key, .. } => {
            if !devices.keys_held.contains(&key) {
                devices.keys_held.push(key);
            }
        }
        InputEvent::KeyUp { key } => devices.keys_held.retain(|key_held| *key_held != key),
        InputEvent::MouseButtonDown {
            button: MouseButtonKind::Left,
        } => devices.left_button_held = true,
        InputEvent::MouseButtonUp {
            button: MouseButtonKind::Left,
        } => devices.left_button_held = false,
        InputEvent::PointerMoved { position } => devices.pointer = Some(position),
        InputEvent::PointerLeft => devices.pointer = None,
        InputEvent::MouseButtonDown {
            button: MouseButtonKind::Other,
        }
        | InputEvent::MouseButtonUp {
            button: MouseButtonKind::Other,
        }
        | InputEvent::MouseWheel { .. } => {}
    }
}

/// The events winit hands over while its events are pumped, and what the keyboard and the mouse
/// hold.
#[derive(Debug, Default)]
pub(crate) struct WindowEvents {
    /// The events of the window since they were last read.
    pub(crate) events: Vec<WindowEvent>,
    /// What the keyboard and the mouse hold.
    pub(crate) input_devices: InputDevices,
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

/// Hands the events that winit holds to the window events, without waiting for new ones, as
/// `SDL_PollEvent` does. Without an event loop, the events already in the window events are the
/// events of the frame.
///
/// Returns `false` when winit stopped.
#[must_use]
pub(crate) fn pump_events_of_window(
    event_loop: Option<&mut EventLoop<()>>,
    window_events: &mut WindowEvents,
) -> bool {
    let Some(event_loop) = event_loop else {
        return true;
    };

    let status = event_loop.pump_app_events(Some(Duration::ZERO), window_events);

    matches!(status, PumpStatus::Continue)
}

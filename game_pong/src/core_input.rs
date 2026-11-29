//! The commands the player gives pong in a frame, and the events of the window they come from.

use std::collections::VecDeque;
use std::time::Duration;

use glam::{IVec2, Vec2};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::KeyCode;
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

// TODO check todo tree
/// A command the player gives pong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InputCommand {
    /// The up key is held.
    KeyMoveUp,
    /// The down key is held.
    KeyMoveDown,
    /// The up key is pressed.
    KeySelectUp,
    /// The down key is pressed.
    KeySelectDown,
    /// A key that chooses the marked menu item is pressed.
    KeyChoose,
    /// The pause key is pressed.
    RequestPauseOnOff,
    /// The escape key is pressed.
    QuitRequested,
    /// The key of the debug interface is pressed.
    RequestDebugOnOff,
    /// The colliders of the debug interface are switched on or off.
    DebugToggleCollisionsOnOff,
    /// The debug camera is dragged with the mouse.
    DebugMouseDrag,
    /// The mouse wheel zooms the debug camera in.
    DebugMouseZoomIn,
    /// The mouse wheel zooms the debug camera out.
    DebugMouseZoomOut,
    // TODO check roland
    /// The pointer is on start game in the startup scene.
    SceneStartupStartGamePointed,
    /// Start game is clicked in the startup scene.
    SceneStartupStartGameSelected,
    /// The pointer is on quit game in the startup scene.
    SceneStartupQuitGamePointed,
    /// Quit game is clicked in the startup scene.
    SceneStartupQuitGameSelected,
    /// The pointer is on start game in the game scene.
    SceneGameStartGamePointed,
    /// Start game is clicked in the game scene.
    SceneGameStartGameSelected,
    /// The pointer is on quit game in the game scene.
    SceneGameQuitGamePointed,
    /// Quit game is clicked in the game scene.
    SceneGameQuitGameSelected,
    /// The player closed the window.
    RequestCloseWindow,
    /// The window changed its size in pixels.
    WindowResized,
}

/// The mouse buttons pong reads.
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
        /// Whether the key repeats while it is held.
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
        /// Where the pointer is in the window, in pixels.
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

/// What the keyboard and the mouse hold between the events of the window.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct InputDevices {
    /// The keys that are held.
    pub(crate) keys_held: Vec<KeyCode>,
    /// Where the pointer is in the window in pixels, or `None` when it is outside the window.
    pub(crate) pointer: Option<Vec2>,
    /// Where the pointer was in the window when the debug interface started its last frame.
    pub(crate) pointer_of_the_frame_before: Option<Vec2>,
    /// Whether the left mouse button is held.
    pub(crate) left_button_held: bool,
    /// The mouse and the window as the debug interface read them when it started its last
    /// frame, which the debug view reads in the frame after it, as the Odin version reads the
    /// state imgui took over in its last new frame.
    pub(crate) mouse_of_the_debug_interface: MouseOfDebugInterface,
}

/// The mouse and the window as the debug interface read them when it started a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct MouseOfDebugInterface {
    /// Where the pointer was in the window in pixels, or `None` when it was outside the window.
    pub(crate) pointer: Option<Vec2>,
    /// How far the pointer moved since the frame before, or zero when it was outside the window
    /// in one of them.
    pub(crate) moved_by: Vec2,
    /// Whether the left mouse button was held.
    pub(crate) left_button_held: bool,
    /// The notches the mouse wheel turned in the frame.
    pub(crate) wheel_notches: f32,
    /// The size of the window in pixels.
    pub(crate) size_of_the_window: IVec2,
}

/// Takes over the mouse and the window for the next frame of the debug interface, as a new frame
/// of imgui takes over the events of the frame: the move of the pointer since the last frame of
/// the interface, the left button and the turns of the wheel.
pub(crate) fn start_frame_of_mouse_of_debug_interface(
    devices: &mut InputDevices,
    wheel_notches: f32,
    size_of_the_window: IVec2,
) {
    let moved_by = match (devices.pointer, devices.pointer_of_the_frame_before) {
        (Some(pointer), Some(pointer_before)) => pointer - pointer_before,
        (Some(_) | None, None) | (None, Some(_)) => Vec2::ZERO,
    };
    devices.pointer_of_the_frame_before = devices.pointer;
    devices.mouse_of_the_debug_interface = MouseOfDebugInterface {
        pointer: devices.pointer,
        moved_by,
        left_button_held: devices.left_button_held,
        wheel_notches,
        size_of_the_window,
    };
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

/// The events winit hands over while its events are pumped.
#[derive(Debug, Default)]
pub(crate) struct WindowEvents {
    /// The events of the window since the events were last pumped.
    pub(crate) events: Vec<WindowEvent>,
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

/// Hands the events that winit holds to an application handler, such as the window events,
/// without waiting for new ones.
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

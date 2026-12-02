//! Reads the commands of a frame from the events of the window, and keeps the queue of the
//! commands until the tick that runs them.

use std::collections::VecDeque;
use std::time::Duration;

use fenrir_utils::graphics::Gpu;
use fenrir_utils::math::{NO_POINTER, get_screen_to_world_2d};
use fenrir_utils::types::{Camera2D, FRect};
use glam::{IVec2, Vec2};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::platform::pump_events::{EventLoopExtPumpEvents, PumpStatus};
use winit::window::{Window, WindowId};

use crate::core_graphics::SurfaceOfWindow;
use crate::core_input::{Input, InputCommand};
use crate::core_rendering::configure_surface_of_window;
use crate::update_controls_frame;

/// The events winit hands over while its events are pumped, and where the pointer is in the
/// window.
#[derive(Debug, Default)]
pub(crate) struct WindowEvents {
    /// The events of the window since the events were last read.
    pub(crate) events: Vec<WindowEvent>,
    /// Where the pointer is in the window in pixels, or `None` when it is outside the window.
    pub(crate) pointer_in_window: Option<Vec2>,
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

/// Returns how often a command is in the commands of a frame.
#[must_use]
pub(crate) fn count_command_in_input(
    commands: &VecDeque<InputCommand>,
    command: InputCommand,
) -> usize {
    commands
        .iter()
        .filter(|command_in_input| **command_in_input == command)
        .count()
}

/// Pumps the events of the window and turns them into the commands of the frame: a closed window,
/// the escape, pause and start keys, the pointer and the clicks on the start item, and a new size
/// of the window, to which it fits the surface and the frame textures.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the event loop, the events and the surface winit and wgpu hand over"
)]
#[expect(
    clippy::too_many_lines,
    reason = "the input of a frame is read in one place, as the Odin procedure does"
)]
#[expect(
    clippy::cast_possible_truncation,
    reason = "a pointer in the window is a small number that f32 holds"
)]
#[expect(
    clippy::useless_let_if_seq,
    reason = "the input of a frame is found as the Odin procedure finds it"
)]
pub(crate) fn get_input_from_player(
    input: &mut Input,
    event_loop: &mut EventLoop<()>,
    window_events: &mut WindowEvents,
    world_target: &mut Option<wgpu::Texture>,
    light_target: &mut Option<wgpu::Texture>,
    output_texture: &mut Option<wgpu::Texture>,
    frame_size: &mut IVec2,
    window_size: &mut IVec2,
    window_pixel_size: &mut IVec2,
    window_minimized: &mut bool,
    window: Option<&Window>,
    surface: Option<&mut SurfaceOfWindow>,
    projection_size: IVec2,
    gpu_device: Option<&Gpu>,
    light_format: wgpu::TextureFormat,
    frect_start_item: FRect,
    camera: Camera2D,
) {
    input.commands.clear();

    *window_size = read_size_of_window(window);
    *window_minimized = window.and_then(Window::is_minimized).unwrap_or(false);

    let mut scale = Vec2::new(0.0, 0.0);
    if window_size.x > 0 && window_size.y > 0 {
        scale = projection_size.as_vec2() / window_size.as_vec2();
    }

    let mut pointer_in_window = Vec2::new(0.0, 0.0);
    let mut pointer_on_screen = false;
    if let Some(pointer_in_the_window) = window_events.pointer_in_window {
        pointer_in_window = pointer_in_the_window;
        pointer_on_screen =
            pointer_in_window.x >= 0.0 && pointer_in_window.y >= 0.0 && scale != Vec2::ZERO;
    }

    let mut pointer = NO_POINTER;
    if pointer_on_screen {
        pointer = (pointer_in_window * scale).as_ivec2();
    }

    *window_pixel_size = IVec2::new(0, 0);

    if !pump_events_of_window(event_loop, window_events) {
        input.commands.push_back(InputCommand::RequestCloseWindow);
    }

    let mut window_resized = false;
    let mut left_clicks = 0;

    const EVENT_MAX: usize = 128;
    let event_count = window_events.events.len().min(EVENT_MAX);
    for event in window_events.events.drain(..event_count) {
        #[expect(
            clippy::wildcard_enum_match_arm,
            reason = "as the partial switch of the Odin code, the other events give no command"
        )]
        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => {
                input.commands.push_back(InputCommand::RequestCloseWindow);
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                window_resized = true;
            }
            WindowEvent::KeyboardInput {
                event: key_event,
                is_synthetic,
                ..
            } => {
                if is_synthetic || key_event.state != ElementState::Pressed || key_event.repeat {
                    continue;
                }

                let PhysicalKey::Code(key) = key_event.physical_key else {
                    continue;
                };

                append_commands_of_key_down(&mut input.commands, key);
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => left_clicks += 1,
            WindowEvent::CursorMoved { position, .. } => {
                window_events.pointer_in_window =
                    Some(Vec2::new(position.x as f32, position.y as f32));
            }
            WindowEvent::CursorLeft { .. } => window_events.pointer_in_window = None,
            _ => {}
        }
    }

    let mut start_pointed = false;
    if pointer_on_screen {
        let pointer_in_the_world = get_screen_to_world_2d(pointer, camera);
        start_pointed = pointer_in_the_world.is_some_and(|pointer_in_the_world| {
            let point = pointer_in_the_world.as_vec2();
            frect_start_item.w > 0.0
                && frect_start_item.h > 0.0
                && point.x >= frect_start_item.x
                && point.x <= frect_start_item.x + frect_start_item.w
                && point.y >= frect_start_item.y
                && point.y <= frect_start_item.y + frect_start_item.h
        });
    }
    if start_pointed {
        input
            .commands
            .push_back(InputCommand::SceneStartupStartMenuPointed);
        for _ in 0..left_clicks {
            input
                .commands
                .push_back(InputCommand::SceneStartupStartMenuSelected);
        }
    }

    let size_of_the_window_in_pixels = read_size_of_window(window);

    if size_of_the_window_in_pixels.x > 0 && size_of_the_window_in_pixels.y > 0 {
        *window_pixel_size = size_of_the_window_in_pixels;
        if window_resized {
            input.commands.push_back(InputCommand::WindowResized);
            if let (Some(gpu_device), Some(surface_of_the_window)) = (gpu_device, surface) {
                configure_surface_of_window(gpu_device, surface_of_the_window, *window_pixel_size);
            }
        }
    }

    update_controls_frame(
        world_target,
        light_target,
        output_texture,
        frame_size,
        gpu_device,
        light_format,
        *window_pixel_size,
        input,
    );
}

/// Adds the commands of a key that is pressed down: escape quits, P pauses or goes on, and the
/// start keys choose the start item.
pub(crate) fn append_commands_of_key_down(commands: &mut VecDeque<InputCommand>, key: KeyCode) {
    const SCANCODES_START: [KeyCode; 3] = [KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space];
    if key == KeyCode::Escape {
        commands.push_back(InputCommand::QuitRequested);
    } else if key == KeyCode::KeyP {
        commands.push_back(InputCommand::RequestPauseOnOff);
    } else if SCANCODES_START.contains(&key) {
        commands.push_back(InputCommand::SceneStartupStartMenuChosen);
    }
}

/// Returns whether a command is one of the pointer, which stays in the queue until the next
/// frame brings its own.
#[must_use]
pub(crate) const fn is_command_pointed(command: InputCommand) -> bool {
    match command {
        InputCommand::SceneStartupStartMenuPointed => true,
        InputCommand::RequestPauseOnOff
        | InputCommand::QuitRequested
        | InputCommand::SceneStartupStartMenuChosen
        | InputCommand::SceneStartupStartMenuSelected
        | InputCommand::RequestCloseWindow
        | InputCommand::WindowResized => false,
    }
}

/// Moves the commands of a frame to the back of the queue of the tick, after the commands of the
/// pointer of the frame before are taken out of it.
pub(crate) fn move_commands_of_frame_to_back_of_queue(
    source: &mut VecDeque<InputCommand>,
    destination: &mut VecDeque<InputCommand>,
) {
    remove_commands_from_queue_by_pointed(destination, true);
    while let Some(command) = source.pop_front() {
        destination.push_back(command);
    }
}

/// Takes the commands of the pointer, or the commands that are not of the pointer, out of a
/// queue.
pub(crate) fn remove_commands_from_queue_by_pointed(
    commands: &mut VecDeque<InputCommand>,
    pointed: bool,
) {
    commands.retain(|command| is_command_pointed(*command) != pointed);
}

/// Returns the inner size of the window in pixels, or 0 by 0 when there is no window.
#[must_use]
fn read_size_of_window(window: Option<&Window>) -> IVec2 {
    window.map_or(IVec2::new(0, 0), |window| {
        let size = window.inner_size();
        IVec2::new(
            i32::try_from(size.width).unwrap_or(0),
            i32::try_from(size.height).unwrap_or(0),
        )
    })
}

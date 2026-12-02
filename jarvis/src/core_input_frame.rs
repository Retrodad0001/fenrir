//! Reads the events of the window once a frame and turns them into the commands of the frame.

use std::time::Duration;

use winit::application::ApplicationHandler;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::platform::pump_events::{EventLoopExtPumpEvents, PumpStatus};
use winit::window::WindowId;

use crate::Interface;
use crate::core_graphics::RenderConfiguration;
use crate::core_input::{Input, InputCommand};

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

/// Hands the events that winit holds to an application handler, without waiting for new ones.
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

/// Reads the events of the window of this frame, passes them to the interface and turns them
/// into the commands of the frame.
pub(crate) fn get_input_from_player(
    input: &mut Input,
    event_loop: &mut EventLoop<()>,
    window_events: &mut WindowEvents,
    render_configuration: &mut RenderConfiguration,
    mut interface: Option<&mut Interface>,
) {
    input.commands.clear();

    if !pump_events_of_window(event_loop, window_events) {
        input.commands.push_back(InputCommand::RequestCloseWindow);
    }
    input.window_minimized = render_configuration.window.is_minimized().unwrap_or(false);

    for event in window_events.events.drain(..) {
        if let Some(interface) = interface.as_deref_mut() {
            let _response = interface
                .state
                .on_window_event(&render_configuration.window, &event);
        }

        #[expect(
            clippy::wildcard_enum_match_arm,
            reason = "as the partial switch of the Odin code, the other events give no command"
        )]
        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => {
                input.commands.push_back(InputCommand::RequestCloseWindow);
            }
            WindowEvent::Resized(size) => {
                render_configuration.surface_configuration.width = size.width;
                render_configuration.surface_configuration.height = size.height;
                if size.width > 0 && size.height > 0 {
                    render_configuration.surface.configure(
                        &render_configuration.gpu_device.device,
                        &render_configuration.surface_configuration,
                    );
                }
            }
            WindowEvent::KeyboardInput {
                event: key_event, ..
            } if key_event.state == ElementState::Pressed
                && key_event.physical_key == PhysicalKey::Code(KeyCode::Escape) =>
            {
                input.commands.push_back(InputCommand::QuitRequested);
            }
            _ => {}
        }
    }
}

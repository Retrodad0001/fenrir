//! Reads the input of a frame: the events of the window, the held keys and the pointer, which
//! become the commands of the frame, and moves the commands of the frames into the ticks.

use std::collections::VecDeque;

use fenrir_utils::asset_management::{AtlasArray, Pack};
use fenrir_utils::graphics::Gpu;
use fenrir_utils::math::NO_POINTER;
use fenrir_utils::types::FRect;
use glam::{IVec2, Vec2};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::EventLoop;
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::Window;

use crate::core_debug::{
    is_mouse_taken_by_debug_interface, process_event_of_debug_interface,
    read_pixels_per_point_of_window,
};
use crate::core_graphics::{Font, Logo, QuitChoice};
use crate::core_input::{
    INPUT_COMMAND_COUNT, INPUT_COMMANDS, Input, InputCommand, InputDevices, InputEvent,
    MouseButtonKind, WindowEvents, accumulate_whole_notches_of_wheel, pump_events_of_window,
    update_input_devices_with_event,
};
use crate::core_rendering::{FONT_COUNT, LOGO_MAX, read_pixel_size_of_window};
use crate::core_scenes::SceneKind;
use crate::scene_startup::MenuChoice;
use crate::{
    BUTTON_KIND_COUNT, ButtonKind, DebugInfo, MENU_CHOICE_KIND_COUNT, MENU_CHOICE_KINDS,
    QUIT_CHOICE_KIND_COUNT, QUIT_CHOICE_KINDS, read_of_button_kind, read_of_menu_choice_kind,
    read_of_quit_choice_kind, update_controls_frame,
};

/// Returns the turns of the wheel the commands hold: up for every zoom in, down for every zoom
/// out.
#[must_use]
pub(crate) fn calculate_wheel_notches(commands: &VecDeque<InputCommand>) -> i32 {
    let mut result: i32 = 0;
    for command in commands {
        #[expect(
            clippy::wildcard_enum_match_arm,
            reason = "as the partial switch of the Odin code, the other commands do not turn the wheel"
        )]
        match command {
            InputCommand::DebugMouseZoomIn => result += 1,
            InputCommand::DebugMouseZoomOut => result -= 1,
            _ => {}
        }
    }

    result
}

/// Reads the input of a frame into its commands: pumps the events of the window and maps each to
/// its command, adds the held keys and the drag of the debug camera, runs the controls of the
/// frame, and adds the menu items and the buttons under the pointer. Without an event loop, the
/// events already in the window events are the events of the frame, and the sizes of the window
/// are the size the game draws at. The size of the window and the pointer are in physical
/// pixels, as SDL reports them on Windows for a window without high pixel density. As the
/// keyboard state of SDL, a key down is a repeat when the key is already held, the key presses
/// winit makes up when the window gains focus are left out, and losing the focus lets go of
/// every key.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the event loop, the events and the size without a window winit hands over"
)]
#[expect(
    clippy::too_many_lines,
    reason = "the input of a frame is read in one procedure, as in the Odin code"
)]
#[expect(
    clippy::useless_let_if_seq,
    reason = "the values are set as the Odin procedure sets them"
)]
pub(crate) fn get_input_from_player(
    debug_enabled: bool,
    debug_info: &mut DebugInfo,
    scene_kind: Option<&SceneKind>,
    hud_height: f32,
    projection_size: IVec2,
    font_page_format: wgpu::TextureFormat,
    font_page_width: i32,
    font_page_padding: i32,
    font_page_leading: f32,
    event_loop: Option<&mut EventLoop<()>>,
    window_events: &mut WindowEvents,
    window: Option<&Window>,
    window_size_without_window: IVec2,
    window_size: &mut IVec2,
    window_pixel_size: &mut IVec2,
    window_minimized: &mut bool,
    gpu_device: Option<&Gpu>,
    atlas_surface: Option<&image::RgbaImage>,
    logos: &[Logo; LOGO_MAX],
    fonts: &mut [Font; FONT_COUNT],
    asset_pack: &Pack,
    atlases: &mut Option<AtlasArray>,
    places_of_the_buttons: [FRect; BUTTON_KIND_COUNT],
    menu_choices: [MenuChoice; MENU_CHOICE_KIND_COUNT],
    quit_choices: [QuitChoice; QUIT_CHOICE_KIND_COUNT],
    input: &mut Input,
) {
    input.commands.clear();

    *window_size = read_pixel_size_of_window(window, window_size_without_window);
    *window_pixel_size = read_pixel_size_of_window(window, window_size_without_window);
    *window_minimized = window.and_then(Window::is_minimized).unwrap_or(false);
    if let Some(interface) = debug_info.interface.as_mut() {
        interface.window_pixel_size = *window_pixel_size;
        interface.pixels_per_point = read_pixels_per_point_of_window(window);
    }

    let mut scale = Vec2::new(0.0, 0.0);
    if window_size.x > 0 && window_size.y > 0 {
        scale = projection_size.as_vec2() / window_size.as_vec2();
    }

    let debug_input_read = debug_info.ui_started && debug_enabled;
    if debug_input_read && debug_info.collisions_toggle_clicked {
        input
            .commands
            .push_back(InputCommand::DebugToggleCollisionsOnOff);
        debug_info.collisions_toggle_clicked = false;
    }

    if !pump_events_of_window(event_loop, window_events) {
        input.commands.push_back(InputCommand::RequestCloseWindow);
    }

    let mut mouse_clicked = false;
    let mut mouse_taken_by_debug_interface = false;
    let mut drag_in_the_window = Vec2::new(0.0, 0.0);
    let events_of_the_frame: Vec<WindowEvent> = std::mem::take(&mut window_events.events);
    for event in events_of_the_frame {
        let pointer_before = window_events.input_devices.pointer;
        let input_event = convert_window_event_to_input_event(&event, &window_events.input_devices);
        if let Some(input_event) = input_event {
            update_input_devices_with_event(&mut window_events.input_devices, input_event);
            if debug_info.ui_started {
                process_event_of_debug_interface(debug_info, input_event);
            }
        }

        let mut mouse_taken = false;
        if debug_input_read {
            mouse_taken = is_mouse_taken_by_debug_interface(debug_info);
            mouse_taken_by_debug_interface = mouse_taken;
        }

        #[expect(
            clippy::wildcard_enum_match_arm,
            reason = "as the partial switch of the Odin code, the other events give no command"
        )]
        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => {
                input.commands.push_back(InputCommand::RequestCloseWindow);
            }
            WindowEvent::Resized(_) => input.commands.push_back(InputCommand::WindowResized),
            WindowEvent::Focused(false) => window_events.input_devices.keys_held.clear(),
            WindowEvent::KeyboardInput { .. } => {
                let Some(InputEvent::KeyDown { key, repeat: false }) = input_event else {
                    continue;
                };

                append_commands_of_key_down(&mut input.commands, key);
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                if !mouse_taken {
                    mouse_clicked = true;
                }
            }
            WindowEvent::CursorMoved { .. } => {
                if let (Some(pointer_after), Some(pointer_before)) =
                    (window_events.input_devices.pointer, pointer_before)
                    && debug_input_read
                    && !mouse_taken
                    && window_events.input_devices.left_button_held
                {
                    drag_in_the_window += pointer_after - pointer_before;
                }
            }
            WindowEvent::MouseWheel { .. } => {
                let Some(InputEvent::MouseWheel {
                    notches: notches_of_the_event,
                }) = input_event
                else {
                    continue;
                };

                let notches = accumulate_whole_notches_of_wheel(
                    &mut window_events.input_devices,
                    notches_of_the_event,
                );
                if !debug_input_read || mouse_taken {
                    continue;
                }

                for _ in 0..notches {
                    input.commands.push_back(InputCommand::DebugMouseZoomIn);
                }

                for _ in notches..0 {
                    input.commands.push_back(InputCommand::DebugMouseZoomOut);
                }
            }
            _ => {}
        }
    }

    let mut drag = IVec2::new(0, 0);
    if drag_in_the_window != Vec2::new(0.0, 0.0) {
        input.commands.push_back(InputCommand::DebugMouseDrag);
        drag = (drag_in_the_window * scale).as_ivec2();
    }

    let mut pointer = NO_POINTER;
    if let Some(pointer_in_the_window) = window_events.input_devices.pointer
        && scale != Vec2::new(0.0, 0.0)
        && pointer_in_the_window.x >= 0.0
        && pointer_in_the_window.y >= 0.0
    {
        pointer = (pointer_in_the_window * scale).as_ivec2();
    }

    let keys_held = &window_events.input_devices.keys_held;
    if keys_held.contains(&KeyCode::KeyW) || keys_held.contains(&KeyCode::ArrowUp) {
        input.commands.push_back(InputCommand::KeyMoveUp);
    }

    if keys_held.contains(&KeyCode::KeyS) || keys_held.contains(&KeyCode::ArrowDown) {
        input.commands.push_back(InputCommand::KeyMoveDown);
    }

    if keys_held.contains(&KeyCode::KeyA) || keys_held.contains(&KeyCode::ArrowLeft) {
        input.commands.push_back(InputCommand::KeyMoveLeft);
    }

    if keys_held.contains(&KeyCode::KeyD) || keys_held.contains(&KeyCode::ArrowRight) {
        input.commands.push_back(InputCommand::KeyMoveRight);
    }

    update_controls_frame(
        debug_enabled,
        debug_info,
        scene_kind,
        hud_height,
        projection_size,
        *window_pixel_size,
        font_page_format,
        font_page_width,
        font_page_padding,
        font_page_leading,
        gpu_device,
        atlas_surface,
        logos,
        fonts,
        asset_pack,
        atlases,
        pointer,
        drag,
        input,
    );

    let mut debug_enabled_after_the_frame = debug_enabled;
    if debug_info.ui_started && input.commands.contains(&InputCommand::RequestDebugOnOff) {
        debug_enabled_after_the_frame = !debug_enabled;
    }

    if debug_enabled_after_the_frame
        || mouse_taken_by_debug_interface
        || pointer.x < 0
        || pointer.y < 0
    {
        return;
    }

    add_commands_of_the_pointer(
        &mut input.commands,
        scene_kind,
        pointer,
        mouse_clicked,
        places_of_the_buttons,
        menu_choices,
        quit_choices,
    );
}

/// Adds the commands of a key that went down without repeating: escape asks to quit, F12 switches
/// the debug interface, P pauses, enter, the enter of the numpad and space choose and drop a
/// bomb, up and W select up, and down and S select down. The other keys give no command.
pub(crate) fn append_commands_of_key_down(commands: &mut VecDeque<InputCommand>, key: KeyCode) {
    #[expect(
        clippy::wildcard_enum_match_arm,
        reason = "as the partial switch of the Odin code, the other keys give no command"
    )]
    match key {
        KeyCode::Escape => commands.push_back(InputCommand::QuitRequested),
        KeyCode::F12 => commands.push_back(InputCommand::RequestDebugOnOff),
        KeyCode::KeyP => commands.push_back(InputCommand::RequestPauseOnOff),
        KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
            commands.push_back(InputCommand::KeyChoose);
            commands.push_back(InputCommand::KeyDropBomb);
        }
        KeyCode::ArrowUp | KeyCode::KeyW => commands.push_back(InputCommand::KeySelectUp),
        KeyCode::ArrowDown | KeyCode::KeyS => commands.push_back(InputCommand::KeySelectDown),
        _ => {}
    }
}

/// The commands a target of the pointer gives: when the pointer is over it, and when it is
/// clicked.
#[derive(Clone, Copy, Debug)]
struct CommandsOfChoice {
    /// The command when the pointer is over the target.
    pointed: InputCommand,
    /// The command when the target is clicked.
    selected: InputCommand,
}

/// Adds the commands of the pointer of a frame: the menu items and the answers of the quit
/// question under the pointer are pointed, and with a click of the left button they and the
/// buttons under the pointer are selected. The commands follow in the order of the enum, as the
/// bit set of the Odin code holds them.
#[expect(
    clippy::too_many_lines,
    reason = "the targets of every scene are read in one switch, as in the Odin code"
)]
#[expect(
    clippy::collapsible_match,
    reason = "the scenes are matched as the switch of the Odin code"
)]
pub(crate) fn add_commands_of_the_pointer(
    commands: &mut VecDeque<InputCommand>,
    scene_kind: Option<&SceneKind>,
    pointer: IVec2,
    mouse_clicked: bool,
    places_of_the_buttons: [FRect; BUTTON_KIND_COUNT],
    menu_choices: [MenuChoice; MENU_CHOICE_KIND_COUNT],
    quit_choices: [QuitChoice; QUIT_CHOICE_KIND_COUNT],
) {
    let mut commands_of_the_pointer = [false; INPUT_COMMAND_COUNT];
    let point = pointer.as_vec2();
    match scene_kind {
        Some(SceneKind::Startup(_)) => {
            let commands_of_the_menu_choices = [
                CommandsOfChoice {
                    pointed: InputCommand::SceneStartupStartGameChoicePointed,
                    selected: InputCommand::SceneStartupStartGameChoiceSelected,
                },
                CommandsOfChoice {
                    pointed: InputCommand::SceneStartupQuitGameChoicePointed,
                    selected: InputCommand::SceneStartupQuitGameChoiceSelected,
                },
            ];
            for menu_choice in MENU_CHOICE_KINDS {
                if !is_point_in_frect(
                    point,
                    read_of_menu_choice_kind(&menu_choices, menu_choice).place,
                ) {
                    continue;
                }

                let commands_of_the_choice =
                    read_of_menu_choice_kind(&commands_of_the_menu_choices, menu_choice);
                add_command_to_set(&mut commands_of_the_pointer, commands_of_the_choice.pointed);
                if mouse_clicked {
                    add_command_to_set(
                        &mut commands_of_the_pointer,
                        commands_of_the_choice.selected,
                    );
                }
            }
        }
        Some(SceneKind::Game(_)) => {
            let commands_of_the_quit_choices = [
                CommandsOfChoice {
                    pointed: InputCommand::SceneGameQuitYesChoicePointed,
                    selected: InputCommand::SceneGameQuitYesChoiceSelected,
                },
                CommandsOfChoice {
                    pointed: InputCommand::SceneGameQuitContinueChoicePointed,
                    selected: InputCommand::SceneGameQuitContinueChoiceSelected,
                },
            ];
            for quit_choice in QUIT_CHOICE_KINDS {
                if !is_point_in_frect(
                    point,
                    read_of_quit_choice_kind(&quit_choices, quit_choice).place,
                ) {
                    continue;
                }

                let commands_of_the_choice =
                    read_of_quit_choice_kind(&commands_of_the_quit_choices, quit_choice);
                add_command_to_set(&mut commands_of_the_pointer, commands_of_the_choice.pointed);
                if mouse_clicked {
                    add_command_to_set(
                        &mut commands_of_the_pointer,
                        commands_of_the_choice.selected,
                    );
                }
            }

            if mouse_clicked
                && is_point_in_frect(
                    point,
                    *read_of_button_kind(&places_of_the_buttons, ButtonKind::Restart),
                )
            {
                add_command_to_set(
                    &mut commands_of_the_pointer,
                    InputCommand::SceneGameRestartButtonSelected,
                );
            }

            if mouse_clicked
                && is_point_in_frect(
                    point,
                    *read_of_button_kind(&places_of_the_buttons, ButtonKind::NextLevel),
                )
            {
                add_command_to_set(
                    &mut commands_of_the_pointer,
                    InputCommand::SceneGameNextLevelButtonSelected,
                );
            }
        }
        Some(SceneKind::GameWon(_)) => {
            if mouse_clicked
                && is_point_in_frect(
                    point,
                    *read_of_button_kind(&places_of_the_buttons, ButtonKind::GoToMenu),
                )
            {
                add_command_to_set(
                    &mut commands_of_the_pointer,
                    InputCommand::SceneGameWonGoToMenuButtonSelected,
                );
            }
        }
        None => {}
    }

    for (command, command_in_the_set) in INPUT_COMMANDS.into_iter().zip(commands_of_the_pointer) {
        if command_in_the_set {
            commands.push_back(command);
        }
    }
}

/// Moves the commands of a frame into the input of the ticks: the waiting commands that only
/// belong to one frame leave, and the commands of the frame follow the others.
pub(crate) fn move_commands_of_the_frame_into_the_tick_input(
    frame_commands: &VecDeque<InputCommand>,
    tick_input: &mut Input,
) {
    const COMMANDS_OF_ONE_FRAME: [InputCommand; 9] = [
        InputCommand::RequestDebugOnOff,
        InputCommand::DebugMouseZoomIn,
        InputCommand::DebugMouseZoomOut,
        InputCommand::DebugMouseDrag,
        InputCommand::DebugToggleCollisionsOnOff,
        InputCommand::SceneStartupStartGameChoicePointed,
        InputCommand::SceneStartupQuitGameChoicePointed,
        InputCommand::SceneGameQuitYesChoicePointed,
        InputCommand::SceneGameQuitContinueChoicePointed,
    ];
    tick_input
        .commands
        .retain(|command| !COMMANDS_OF_ONE_FRAME.contains(command));
    tick_input.commands.extend(frame_commands.iter().copied());
}

/// Marks a command as set in a set of commands, at the index of the command in
/// `INPUT_COMMANDS`.
fn add_command_to_set(commands: &mut [bool; INPUT_COMMAND_COUNT], command: InputCommand) {
    if let Some(index) = INPUT_COMMANDS
        .iter()
        .position(|command_of_the_set| *command_of_the_set == command)
        && let Some(command_in_the_set) = commands.get_mut(index)
    {
        *command_in_the_set = true;
    }
}

/// Returns the input event of a window event: a key, a mouse button, the pointer or the wheel.
///
/// Returns `None` for a synthetic key press, a release of a key that is not held, a key without
/// a code and every other window event.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a pointer in the window and a turn of the wheel are small numbers that f32 holds"
)]
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "the other events of the window are not read by the debug interface or the held keys"
)]
#[must_use]
fn convert_window_event_to_input_event(
    event: &WindowEvent,
    input_devices: &InputDevices,
) -> Option<InputEvent> {
    match event {
        WindowEvent::KeyboardInput {
            event: key_event,
            is_synthetic,
            ..
        } => {
            let PhysicalKey::Code(key) = key_event.physical_key else {
                return None;
            };
            let key_held = input_devices.keys_held.contains(&key);
            match key_event.state {
                ElementState::Pressed => {
                    if *is_synthetic {
                        return None;
                    }

                    Some(InputEvent::KeyDown {
                        key,
                        repeat: key_held,
                    })
                }
                ElementState::Released => {
                    if !key_held {
                        return None;
                    }

                    Some(InputEvent::KeyUp { key })
                }
            }
        }
        WindowEvent::MouseInput { state, button, .. } => {
            let button = if *button == MouseButton::Left {
                MouseButtonKind::Left
            } else {
                MouseButtonKind::Other
            };
            match state {
                ElementState::Pressed => Some(InputEvent::MouseButtonDown { button }),
                ElementState::Released => Some(InputEvent::MouseButtonUp { button }),
            }
        }
        WindowEvent::CursorMoved { position, .. } => Some(InputEvent::PointerMoved {
            position: Vec2::new(position.x as f32, position.y as f32),
        }),
        WindowEvent::CursorLeft { .. } => Some(InputEvent::PointerLeft),
        WindowEvent::MouseWheel { delta, .. } => {
            const WHEEL_PIXELS_PER_NOTCH: f64 = 120.0;
            let notches = match delta {
                MouseScrollDelta::LineDelta(_, lines) => *lines,
                MouseScrollDelta::PixelDelta(pixels) => (pixels.y / WHEEL_PIXELS_PER_NOTCH) as f32,
            };
            Some(InputEvent::MouseWheel { notches })
        }
        _ => None,
    }
}

/// Returns whether a point is in a rectangle, its edges included.
#[must_use]
fn is_point_in_frect(point: Vec2, frect: FRect) -> bool {
    point.x >= frect.x
        && point.x <= frect.x + frect.w
        && point.y >= frect.y
        && point.y <= frect.y + frect.h
}

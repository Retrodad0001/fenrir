//! The debug interface of dimpact chill game: the panels of the entities and the performance,
//! the camera that zooms and drags over the world, and the log.

use std::sync::Mutex;

use fenrir_utils::file_helpers::{
    LOG_FILE_EXTENSION, create_log_file_beside_program, remove_old_log_files,
};
use std::time::{SystemTime, UNIX_EPOCH};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

use fenrir_utils::graphics::{FRAME_HISTORY_MAX, Gpu};
use fenrir_utils::math::{calculate_screen_rect_in_world, get_screen_to_world_2d};
use fenrir_utils::physics::FRAMES_PER_SECOND;
use fenrir_utils::types::{Camera2D, FColor, FRect};
use glam::IVec2;
use tracing::Level;
use tracing_subscriber::EnvFilter;
use winit::keyboard::KeyCode;
use winit::window::Window;

use crate::core_input::{InputEvent, MouseButtonKind};
use crate::view::{calculate_corner_of_view_inside_level, calculate_height_of_hud_in_world};
use crate::{DebugInfo, DurationsOfFrame, FrameStatistics};

/// The egui context of the debug interface, its renderer and what it draws next, which stand in
/// for the imgui context and its SDL backends.
pub(crate) struct DebugInterface {
    /// The egui context.
    pub(crate) context: egui::Context,
    /// The renderer of egui on the GPU.
    pub(crate) renderer: egui_wgpu::Renderer,
    /// The events of the window egui reads in its next frame.
    pub(crate) pending_events: Vec<egui::Event>,
    /// Where the pointer is, in points.
    pub(crate) pointer: egui::Pos2,
    /// The pixels of the window per point of the interface.
    pub(crate) pixels_per_point: f32,
    /// The size of the window in pixels.
    pub(crate) window_pixel_size: IVec2,
    /// What the last frame of the interface draws, or `None` when it is drawn.
    pub(crate) draw_data: Option<DebugDrawData>,
}

impl std::fmt::Debug for DebugInterface {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DebugInterface")
            .field("pointer", &self.pointer)
            .field("pixels_per_point", &self.pixels_per_point)
            .field("window_pixel_size", &self.window_pixel_size)
            .finish_non_exhaustive()
    }
}

/// The shapes and the textures of a frame of the debug interface, the draw data of imgui.
pub(crate) struct DebugDrawData {
    /// The shapes, cut into triangles.
    pub(crate) primitives: Vec<egui::ClippedPrimitive>,
    /// The changes of the textures, by texture, applied before the shapes are drawn.
    pub(crate) textures_set: Vec<(egui::TextureId, egui::epaint::ImageDelta)>,
    /// The textures freed after the shapes are drawn.
    pub(crate) textures_free: Vec<egui::TextureId>,
    /// The size of the output and its pixels per point.
    pub(crate) screen_descriptor: egui_wgpu::ScreenDescriptor,
}

/// Shows the panel of the entities in the corner of the window, collapsed the first time, with
/// the switch of the colliders and what the scene adds below it. As the window of imgui, whose
/// place and width are set on every frame, it is not moved or resized, and its height follows
/// what it shows.
///
/// Returns whether the panel is open.
#[must_use]
pub(crate) fn begin_entities_panel(
    context: &egui::Context,
    colliders_visible: bool,
    collisions_toggle_clicked: &mut bool,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) -> bool {
    const ENTITY_PANEL_WIDTH: f32 = 680.0;
    let response = egui::Window::new(format!("{title} entities"))
        .fixed_pos(egui::pos2(0.0, 0.0))
        .min_width(ENTITY_PANEL_WIDTH)
        .max_width(ENTITY_PANEL_WIDTH)
        .resizable(false)
        .default_open(false)
        .show(context, |ui| {
            ui.set_min_width(ui.available_width());
            let _view_shown =
                egui::CollapsingHeader::new("view")
                    .default_open(true)
                    .show(ui, |ui| {
                        let mut colliders_visible_shown = colliders_visible;
                        if ui
                            .checkbox(&mut colliders_visible_shown, "collisions")
                            .clicked()
                        {
                            *collisions_toggle_clicked = true;
                        }
                    });
            add_contents(ui);
        });

    response.is_some_and(|response| response.inner.is_some())
}

/// Starts a frame of the debug interface when it has started.
///
/// Returns the context of the interface, or `None` when it has not started.
#[must_use]
pub(crate) fn begin_frame_of_debug_interface(debug_info: &mut DebugInfo) -> Option<egui::Context> {
    if !debug_info.ui_started {
        return None;
    }

    let interface = debug_info.interface.as_mut()?;
    let display_size = interface.window_pixel_size.as_vec2() / interface.pixels_per_point;
    let mut raw_input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(display_size.x, display_size.y),
        )),
        events: std::mem::take(&mut interface.pending_events),
        ..egui::RawInput::default()
    };
    if let Some(viewport) = raw_input.viewports.get_mut(&egui::ViewportId::ROOT) {
        viewport.native_pixels_per_point = Some(interface.pixels_per_point);
    }
    interface.context.begin_pass(raw_input);

    Some(interface.context.clone())
}

/// Returns the share of a frame a duration takes.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "a frame time in nanoseconds keeps enough precision in f32 to draw it"
)]
pub(crate) fn calculate_share_of_a_frame(duration_ns: u32, nanoseconds_per_second: f32) -> f32 {
    duration_ns as f32 * FRAMES_PER_SECOND as f32 / nanoseconds_per_second
}

/// Returns the height in the graph of a share of a frame: two frames at the top, none at the
/// bottom.
#[must_use]
#[expect(
    clippy::suboptimal_flops,
    reason = "the Odin procedure rounds the product and the difference one by one"
)]
pub(crate) fn calculate_y_of_share_in_graph(y: f32, height: f32, share_of_a_frame: f32) -> f32 {
    const SHARE_AT_THE_TOP: f32 = 2.0;
    y + height - (share_of_a_frame / SHARE_AT_THE_TOP).clamp(0.0, 1.0) * height
}

/// Returns the label of a frame time: its name, its milliseconds and its share of a frame.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "a frame time in nanoseconds keeps enough precision in f32 to show it"
)]
pub(crate) fn determine_frame_time_text_based_on_duration(
    name: &str,
    duration_ns: u32,
    nanoseconds_per_second: f32,
) -> String {
    const NANOSECONDS_PER_MILLISECOND: f32 = 1_000_000.0;
    const PERCENT_PER_FRAME: f32 = 100.0;
    format!(
        "frame time {name} {:.3} ms, {:.1}%",
        duration_ns as f32 / NANOSECONDS_PER_MILLISECOND,
        calculate_share_of_a_frame(duration_ns, nanoseconds_per_second) * PERCENT_PER_FRAME
    )
}

/// A mark of the graph of the performance panel: a share of a frame with its text and its line.
#[derive(Clone, Copy, Debug)]
struct MarkOfGraph {
    /// The share of a frame the mark stands at.
    share: f32,
    /// The text beside the mark.
    text: &'static str,
    /// Where the text is anchored to the mark.
    anchor: egui::Align2,
    /// The color of the line of the mark.
    line_color: FColor,
}

/// Shows the panel of the performance in the other corner of the window, collapsed the first
/// time: the frames per second, the size of the world, the times of the last frames and their
/// graph.
#[expect(
    clippy::cast_precision_loss,
    reason = "the frame history, the graph and the size of the world are far below the size where f32 loses whole units"
)]
#[expect(
    clippy::too_many_lines,
    reason = "the panel is shown in one procedure, as in the Odin code"
)]
pub(crate) fn draw_performance_panel(
    context: &egui::Context,
    frame_statistics: &FrameStatistics,
    title: &str,
    nanoseconds_per_second: f32,
    color_component_max: f32,
    scene_name: &str,
    bytes_of_the_world_state: usize,
) {
    let create_color_of_bytes = |red: f32, green: f32, blue: f32, alpha: f32| {
        FColor::new(
            red / color_component_max,
            green / color_component_max,
            blue / color_component_max,
            alpha / color_component_max,
        )
    };
    let width_of_the_display = context.content_rect().width();

    const PERFORMANCE_PANEL_WIDTH: f32 = 420.0;
    let _response = egui::Window::new(format!("{title} performance"))
        .pivot(egui::Align2::RIGHT_TOP)
        .fixed_pos(egui::pos2(width_of_the_display, 0.0))
        .min_width(PERFORMANCE_PANEL_WIDTH)
        .max_width(PERFORMANCE_PANEL_WIDTH)
        .resizable(false)
        .default_open(false)
        .show(context, |ui| {
            ui.set_min_width(ui.available_width());
            let _fps = ui.label(format!("fps {}", frame_statistics.frames_per_second));

            const BYTES_PER_KILOBYTE: f32 = 1024.0;
            let _world_state = ui.label(format!(
                "world state {scene_name} {:.1} KB",
                bytes_of_the_world_state as f32 / BYTES_PER_KILOBYTE
            ));

            let read_total_duration = |durations_of_the_frame: DurationsOfFrame| {
                durations_of_the_frame
                    .tick_duration_ns
                    .saturating_add(durations_of_the_frame.render_duration_ns)
            };

            let newest =
                (frame_statistics.frame_duration_index + FRAME_HISTORY_MAX - 1) % FRAME_HISTORY_MAX;
            let durations_of_the_newest_frame = frame_statistics
                .durations_of_the_frames
                .get(newest)
                .copied()
                .unwrap_or_default();
            let render_color = create_color_of_bytes(250.0, 170.0, 60.0, color_component_max);
            let tick_color = create_color_of_bytes(66.0, 150.0, 250.0, color_component_max);
            let total_color = create_color_of_bytes(180.0, 90.0, 240.0, color_component_max);
            let labels = [
                (
                    determine_frame_time_text_based_on_duration(
                        "tick",
                        durations_of_the_newest_frame.tick_duration_ns,
                        nanoseconds_per_second,
                    ),
                    tick_color,
                ),
                (
                    determine_frame_time_text_based_on_duration(
                        "render",
                        durations_of_the_newest_frame.render_duration_ns,
                        nanoseconds_per_second,
                    ),
                    render_color,
                ),
                (
                    determine_frame_time_text_based_on_duration(
                        "total",
                        read_total_duration(durations_of_the_newest_frame),
                        nanoseconds_per_second,
                    ),
                    total_color,
                ),
            ];
            let _labels = ui.horizontal_wrapped(|ui| {
                for (label, color) in labels {
                    let _label = ui.add(
                        egui::Label::new(
                            egui::RichText::new(label).color(convert_fcolor_to_color32(color)),
                        )
                        .extend(),
                    );
                }
            });

            let area_width = ui.available_width();

            const GRAPH_HEIGHT: f32 = 80.0;
            let (area, _area_response) =
                ui.allocate_exact_size(egui::vec2(area_width, GRAPH_HEIGHT), egui::Sense::hover());
            let painter = ui.painter_at(area);

            const LABEL_MARGIN: f32 = 36.0;
            let frect = FRect::new(
                area.min.x + LABEL_MARGIN,
                area.min.y,
                (area_width - LABEL_MARGIN).max(0.0),
                GRAPH_HEIGHT,
            );
            let plot_background_color = create_color_of_bytes(0.0, 0.0, 0.0, 160.0);
            let _background = painter.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(frect.x, frect.y),
                    egui::pos2(frect.x + frect.w, frect.y + frect.h),
                ),
                0.0,
                convert_fcolor_to_color32(plot_background_color),
            );

            let grid_color = create_color_of_bytes(160.0, 160.0, 160.0, 60.0);
            let mark_text_color = create_color_of_bytes(160.0, 160.0, 160.0, color_component_max);
            let marks = [
                MarkOfGraph {
                    share: 0.0,
                    text: "0%",
                    anchor: egui::Align2::RIGHT_BOTTOM,
                    line_color: FColor::new(0.0, 0.0, 0.0, 0.0),
                },
                MarkOfGraph {
                    share: 0.5,
                    text: "50%",
                    anchor: egui::Align2::RIGHT_CENTER,
                    line_color: grid_color,
                },
                MarkOfGraph {
                    share: 1.0,
                    text: "100%",
                    anchor: egui::Align2::RIGHT_CENTER,
                    line_color: create_color_of_bytes(230.0, 60.0, 60.0, color_component_max),
                },
                MarkOfGraph {
                    share: 1.5,
                    text: "150%",
                    anchor: egui::Align2::RIGHT_CENTER,
                    line_color: grid_color,
                },
                MarkOfGraph {
                    share: 2.0,
                    text: "200%",
                    anchor: egui::Align2::RIGHT_TOP,
                    line_color: grid_color,
                },
            ];
            for mark in marks {
                let y_of_the_share_in_the_graph =
                    calculate_y_of_share_in_graph(frect.y, frect.h, mark.share);

                const MARK_FONT_SIZE: f32 = 11.0;
                const MARK_GAP: f32 = 4.0;
                let _text = painter.text(
                    egui::pos2(frect.x - MARK_GAP, y_of_the_share_in_the_graph),
                    mark.anchor,
                    mark.text,
                    egui::FontId::proportional(MARK_FONT_SIZE),
                    convert_fcolor_to_color32(mark_text_color),
                );
                let _line = painter.line_segment(
                    [
                        egui::pos2(frect.x, y_of_the_share_in_the_graph),
                        egui::pos2(frect.x + frect.w, y_of_the_share_in_the_graph),
                    ],
                    egui::Stroke::new(1.0, convert_fcolor_to_color32(mark.line_color)),
                );
            }

            let step = frect.w / (FRAME_HISTORY_MAX - 1) as f32;
            type ReadOfDuration = fn(DurationsOfFrame) -> u32;
            let series: [(ReadOfDuration, FColor); 3] = [
                (read_total_duration, total_color),
                (
                    |durations_of_the_frame| durations_of_the_frame.render_duration_ns,
                    render_color,
                ),
                (
                    |durations_of_the_frame| durations_of_the_frame.tick_duration_ns,
                    tick_color,
                ),
            ];
            for (read_duration, color) in series {
                let points: Vec<egui::Pos2> = (0..FRAME_HISTORY_MAX)
                    .map(|sample| {
                        let duration_ns = frame_statistics
                            .durations_of_the_frames
                            .get(
                                (frame_statistics.frame_duration_index + sample)
                                    % FRAME_HISTORY_MAX,
                            )
                            .copied()
                            .map_or(0, read_duration);
                        egui::pos2(
                            calculate_x_of_sample_in_graph(frect.x, step, sample as f32),
                            calculate_y_of_share_in_graph(
                                frect.y,
                                frect.h,
                                calculate_share_of_a_frame(duration_ns, nanoseconds_per_second),
                            ),
                        )
                    })
                    .collect();
                let _series = painter.add(egui::Shape::line(
                    points,
                    egui::Stroke::new(1.5, convert_fcolor_to_color32(color)),
                ));
            }
        });
}

/// Returns the left of a sample in the graph, a step to the right of the sample before it.
#[must_use]
#[expect(
    clippy::suboptimal_flops,
    reason = "the Odin procedure rounds the product and the sum one by one"
)]
fn calculate_x_of_sample_in_graph(x: f32, step: f32, sample: f32) -> f32 {
    x + step * sample
}

/// Ends the frame of the debug interface and keeps what it draws, as `imgui.Render`.
pub(crate) fn end_frame_of_debug_interface(debug_info: &mut DebugInfo) {
    let Some(interface) = debug_info.interface.as_mut() else {
        return;
    };

    let mut full_output = interface.context.end_pass();
    let primitives = interface
        .context
        .tessellate(full_output.shapes, full_output.pixels_per_point);
    let (mut textures_set, mut textures_free) = interface
        .draw_data
        .take()
        .map_or_default(|draw_data| (draw_data.textures_set, draw_data.textures_free));
    let textures_set_of_the_frame = std::mem::take(&mut full_output.textures_delta.set);
    let textures_free_of_the_frame = std::mem::take(&mut full_output.textures_delta.free);
    textures_set.retain(|(id, _)| !textures_free_of_the_frame.contains(id));
    for (id, image_deltas) in textures_set_of_the_frame {
        for image_delta in image_deltas {
            if image_delta.is_whole() {
                textures_set.retain(|(id_before, _)| *id_before != id);
            }
            textures_set.push((id, image_delta));
        }
    }
    for id in textures_free_of_the_frame {
        if !textures_free.contains(&id) {
            textures_free.push(id);
        }
    }
    interface.draw_data = Some(DebugDrawData {
        primitives,
        textures_set,
        textures_free,
        screen_descriptor: egui_wgpu::ScreenDescriptor {
            size_in_pixels: [
                u32::try_from(interface.window_pixel_size.x).unwrap_or(0),
                u32::try_from(interface.window_pixel_size.y).unwrap_or(0),
            ],
            pixels_per_point: full_output.pixels_per_point,
        },
    });
}

/// Returns whether the debug interface wants the mouse, as `WantCaptureMouse` of imgui.
#[must_use]
pub(crate) fn is_mouse_taken_by_debug_interface(debug_info: &DebugInfo) -> bool {
    debug_info
        .interface
        .as_ref()
        .is_some_and(|interface| interface.context.egui_wants_pointer_input())
}

/// Returns the debug camera after the drag of the mouse, kept inside the level, and after the
/// turns of the wheel, which zoom around the pointer.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
#[expect(
    clippy::cast_precision_loss,
    reason = "a few turns of the wheel are far below the size where f32 loses whole turns"
)]
pub(crate) fn move_camera_of_debug_view(
    debug_enabled: bool,
    debug_camera: Camera2D,
    level_size: Option<IVec2>,
    wheel_notches: i32,
    drag: IVec2,
    pointer: IVec2,
    projection_size: IVec2,
    hud_height: f32,
) -> Camera2D {
    if !debug_enabled {
        return debug_camera;
    }

    let mut debug_camera = debug_camera;

    let screen_size = projection_size;
    let camera_before_the_drag = debug_camera;
    let rect_of_the_view_before_the_drag =
        calculate_screen_rect_in_world(camera_before_the_drag, screen_size);
    let corner_after_the_drag = get_screen_to_world_2d(-drag, camera_before_the_drag);
    let hud_before_the_drag = calculate_height_of_hud_in_world(hud_height, camera_before_the_drag);
    if let (
        Some(rect_of_the_view_before_the_drag),
        Some(corner_after_the_drag),
        Some(hud_before_the_drag),
    ) = (
        rect_of_the_view_before_the_drag,
        corner_after_the_drag,
        hud_before_the_drag,
    ) && drag != IVec2::new(0, 0)
    {
        let corner_of_the_view_inside_the_level = calculate_corner_of_view_inside_level(
            level_size,
            corner_after_the_drag,
            IVec2::new(
                rect_of_the_view_before_the_drag.w,
                rect_of_the_view_before_the_drag.h,
            ),
            hud_before_the_drag,
        );
        debug_camera = Camera2D::new(
            corner_of_the_view_inside_the_level,
            camera_before_the_drag.zoom_factor,
        );
    }

    let camera_before_the_wheel = debug_camera;
    let mut pointer = pointer;
    if pointer.x < 0 || pointer.y < 0 {
        pointer = projection_size / 2;
    }
    let Some(world_point) = get_screen_to_world_2d(pointer, camera_before_the_wheel) else {
        return debug_camera;
    };
    if wheel_notches == 0 {
        return debug_camera;
    }

    const ZOOM_MAX: f32 = 4.0;
    const ZOOM_MIN: f32 = 0.25;
    const ZOOM_STEP: f32 = 1.25;
    let zoom = (camera_before_the_wheel.zoom_factor * ZOOM_STEP.powf(wheel_notches as f32))
        .clamp(ZOOM_MIN, ZOOM_MAX);
    let camera_zoomed_at_the_origin = Camera2D::new(IVec2::new(0, 0), zoom);
    let point_from_the_corner = get_screen_to_world_2d(pointer, camera_zoomed_at_the_origin);
    let rect_of_the_zoomed_view =
        calculate_screen_rect_in_world(camera_zoomed_at_the_origin, screen_size);
    let hud_of_the_zoomed_view =
        calculate_height_of_hud_in_world(hud_height, camera_zoomed_at_the_origin);
    let (Some(point_from_the_corner), Some(rect_of_the_zoomed_view), Some(hud_of_the_zoomed_view)) = (
        point_from_the_corner,
        rect_of_the_zoomed_view,
        hud_of_the_zoomed_view,
    ) else {
        return debug_camera;
    };

    let corner_of_the_view_inside_the_level = calculate_corner_of_view_inside_level(
        level_size,
        world_point - point_from_the_corner,
        IVec2::new(rect_of_the_zoomed_view.w, rect_of_the_zoomed_view.h),
        hud_of_the_zoomed_view,
    );

    Camera2D::new(corner_of_the_view_inside_the_level, zoom)
}

/// Passes an event of the window on to the debug interface when it has started, as
/// `imgui_impl_sdl3.ProcessEvent`.
pub(crate) fn process_event_of_debug_interface(debug_info: &mut DebugInfo, event: InputEvent) {
    if !debug_info.ui_started {
        return;
    }

    let Some(interface) = debug_info.interface.as_mut() else {
        return;
    };

    let pixels_per_point = interface.pixels_per_point;
    let egui_event = match event {
        InputEvent::PointerMoved { position } => {
            interface.pointer =
                egui::pos2(position.x / pixels_per_point, position.y / pixels_per_point);
            Some(egui::Event::PointerMoved(interface.pointer))
        }
        InputEvent::PointerLeft => Some(egui::Event::PointerGone),
        InputEvent::MouseButtonDown { button } | InputEvent::MouseButtonUp { button } => {
            Some(egui::Event::PointerButton {
                pos: interface.pointer,
                button: match button {
                    MouseButtonKind::Left => egui::PointerButton::Primary,
                    MouseButtonKind::Other => egui::PointerButton::Secondary,
                },
                pressed: matches!(event, InputEvent::MouseButtonDown { .. }),
                modifiers: egui::Modifiers::default(),
            })
        }
        InputEvent::MouseWheel { notches } => Some(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, notches),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::default(),
        }),
        InputEvent::KeyDown { key, repeat } => {
            convert_key_code_to_key(key).map(|key| egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat,
                modifiers: egui::Modifiers::default(),
            })
        }
        InputEvent::KeyUp { key } => convert_key_code_to_key(key).map(|key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: egui::Modifiers::default(),
        }),
    };

    if let Some(egui_event) = egui_event {
        interface.pending_events.push(egui_event);
    }
}

/// Returns the pixels of the window per point of the debug interface: the scale of the window,
/// or 1 without a window.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "a scale factor of a window is a small number that f32 holds"
)]
pub(crate) fn read_pixels_per_point_of_window(window: Option<&Window>) -> f32 {
    window.map_or(1.0, |window| window.scale_factor() as f32)
}

/// Shows numbers that cannot be changed in a row of fields followed by their label, as
/// `imgui.InputScalarN` and `imgui.InputScalar` with the read-only flag: the fields share the
/// width of an item of imgui, which is a share of the width of the panel.
#[expect(
    clippy::cast_precision_loss,
    reason = "a row holds at most four numbers"
)]
#[expect(
    clippy::suboptimal_flops,
    reason = "imgui rounds the product and the difference one by one"
)]
pub(crate) fn show_read_only_scalars(ui: &mut egui::Ui, label: &str, values: &[i64]) {
    let _row = ui.horizontal(|ui| {
        const ITEM_INNER_SPACING: f32 = 4.0;
        ui.spacing_mut().item_spacing.x = ITEM_INNER_SPACING;
        let count_of_the_values = values.len().max(1) as f32;

        const ITEM_WIDTH_SHARE_OF_THE_WINDOW: f32 = 0.65;
        let width_of_the_item = (ui.available_width() * ITEM_WIDTH_SHARE_OF_THE_WINDOW).trunc();
        let width_of_a_field = ((width_of_the_item
            - ITEM_INNER_SPACING * (count_of_the_values - 1.0))
            / count_of_the_values)
            .trunc()
            .max(1.0);
        for value in values {
            let mut text_of_the_value = value.to_string();
            let _field = ui.add(
                egui::TextEdit::singleline(&mut text_of_the_value)
                    .interactive(false)
                    .desired_width(width_of_a_field),
            );
        }

        let _label = ui.label(label);
    });
}

/// Starts the log on the console and in a new log file beside the program, which write debug
/// lines in a debug build and warnings and errors in a release build. The two newest log files
/// stay; older ones are removed. The tests log to the console only. A log that another part of
/// the program already started stays.
/// SDL is not used, so its log and its metadata, which the identifier names, are not set up.
pub(crate) fn start_logging_and_sdl(title: &str, _identifier: &str, game_version: &str) {
    let level_lowest = if cfg!(debug_assertions) {
        Level::DEBUG
    } else {
        Level::WARN
    };

    let level_of_the_filter = level_lowest.as_str().to_ascii_lowercase();
    let log_filter = format!(
        "warn,game_dimpact_chill_game={level_of_the_filter},fenrir_utils={level_of_the_filter}"
    );
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(log_filter));
    let mut place_of_the_log_file = None;
    let mut error_of_the_log_file = None;
    let file_layer = match (!cfg!(test)).then(|| create_log_file_beside_program(title)) {
        Some(Ok(log_file)) => {
            place_of_the_log_file = Some((log_file.directory, log_file.name));
            Some(
                tracing_subscriber::fmt::layer()
                    .with_ansi(false)
                    .with_writer(Mutex::new(log_file.file)),
            )
        }
        Some(Err(create_error)) => {
            error_of_the_log_file = Some(create_error);
            None
        }
        None => None,
    };
    let console_layer = (!cfg!(test)).then(tracing_subscriber::fmt::layer);
    let test_layer = cfg!(test).then(|| tracing_subscriber::fmt::layer().with_test_writer());
    let started = tracing_subscriber::registry()
        .with(filter)
        .with(console_layer)
        .with(test_layer)
        .with(file_layer)
        .try_init();
    if started.is_err() {
        tracing::debug!("dimpact_chill_game | the log was already started");
    }

    tracing::debug!("{title} | {title} has started");
    if cfg!(debug_assertions) {
        tracing::debug!("{title}");
        tracing::debug!("{title} | version {game_version}");
        let created = determine_civil_time(SystemTime::now());
        tracing::debug!(
            "dimpact_chill_game | debug logging started at {:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            created.year,
            created.month,
            created.day,
            created.hour,
            created.minute,
            created.second
        );
    }

    if let Some(create_error) = error_of_the_log_file {
        tracing::warn!(
            "dimpact_chill_game | the log file could not be created, so the log only goes to the console: {create_error}"
        );
    }
    if let Some((directory, name)) = place_of_the_log_file {
        tracing::debug!("dimpact_chill_game | the log is also written to {directory}{name}");
        if directory.is_empty() {
            tracing::warn!(
                "dimpact_chill_game | the directory of the program was not read, so the log file is in the working directory"
            );
        }
        remove_old_log_files(&directory, title, &name, LOG_FILE_EXTENSION);
    }
}

/// Writes the last line of the log.
pub(crate) fn stop_sdl_and_logging() {
    tracing::debug!("dimpact_chill_game | quit");
}

/// Starts the debug interface on the GPU of the game, drawn into the final frame texture.
///
/// Returns `None` when the game has no GPU, and the game then runs without it.
#[must_use]
pub(crate) fn try_start_debug_interface(
    frame_format: wgpu::TextureFormat,
    window: Option<&Window>,
    gpu_device: Option<&Gpu>,
) -> Option<DebugInterface> {
    let Some(gpu) = gpu_device else {
        tracing::warn!(
            "dimpact_chill_game | starting the debug interface failed, the game runs without it"
        );
        return None;
    };

    let context = egui::Context::default();
    context.set_visuals(egui::Visuals::dark());
    let renderer = egui_wgpu::Renderer::new(
        &gpu.device,
        frame_format,
        egui_wgpu::RendererOptions::default(),
    );

    Some(DebugInterface {
        context,
        renderer,
        pending_events: Vec::new(),
        pointer: egui::Pos2::ZERO,
        pixels_per_point: read_pixels_per_point_of_window(window),
        window_pixel_size: IVec2::ZERO,
        draw_data: None,
    })
}

/// Returns the color of egui of a color, with the bytes `ImGui::ColorConvertFloat4ToU32` makes:
/// each channel clamped between 0 and 1, scaled to a byte and rounded half up.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a color channel is clamped between 0 and 1 before it is scaled to a byte"
)]
#[expect(
    clippy::suboptimal_flops,
    reason = "imgui rounds the product and the sum one by one"
)]
pub(crate) fn convert_fcolor_to_color32(color: FColor) -> egui::Color32 {
    const BYTE_MAX: f32 = 255.0;
    const HALF: f32 = 0.5;
    let to_byte = |channel: f32| (channel.clamp(0.0, 1.0) * BYTE_MAX + HALF) as u8;

    egui::Color32::from_rgba_unmultiplied(
        to_byte(color.r),
        to_byte(color.g),
        to_byte(color.b),
        to_byte(color.a),
    )
}

/// The date and the clock of a time in UTC, as `time.date` and `time.clock` of Odin return them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct CivilTime {
    /// The year.
    year: i64,
    /// The month, 1 for January.
    month: i64,
    /// The day of the month, from 1.
    day: i64,
    /// The hour of the day.
    hour: i64,
    /// The minute of the hour.
    minute: i64,
    /// The second of the minute.
    second: i64,
}

/// Returns the date and the clock of a time in UTC, with the days of the proleptic Gregorian
/// calendar.
#[must_use]
fn determine_civil_time(time: SystemTime) -> CivilTime {
    let seconds = match time.duration_since(UNIX_EPOCH) {
        Ok(since_epoch) => i64::try_from(since_epoch.as_secs()).unwrap_or(i64::MAX),
        Err(before_epoch) => {
            let before_epoch = before_epoch.duration();
            let seconds = i64::try_from(before_epoch.as_secs()).unwrap_or(i64::MAX);
            if before_epoch.subsec_nanos() > 0 {
                -seconds - 1
            } else {
                -seconds
            }
        }
    };

    const SECONDS_PER_DAY: i64 = 86_400;
    let days = seconds.div_euclid(SECONDS_PER_DAY);
    let second_of_the_day = seconds.rem_euclid(SECONDS_PER_DAY);

    const DAYS_FROM_YEAR_0_MARCH_TO_EPOCH: i64 = 719_468;
    let days_from_year_0_march = days + DAYS_FROM_YEAR_0_MARCH_TO_EPOCH;

    const DAYS_PER_ERA: i64 = 146_097;
    let era = days_from_year_0_march.div_euclid(DAYS_PER_ERA);
    let day_of_the_era = days_from_year_0_march.rem_euclid(DAYS_PER_ERA);
    let year_of_the_era = (day_of_the_era - day_of_the_era / 1_460 + day_of_the_era / 36_524
        - day_of_the_era / 146_096)
        / 365;
    let day_of_the_year =
        day_of_the_era - (365 * year_of_the_era + year_of_the_era / 4 - year_of_the_era / 100);
    let month_from_march = (5 * day_of_the_year + 2) / 153;
    let day = day_of_the_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };

    const SECONDS_PER_HOUR: i64 = 3_600;
    const SECONDS_PER_MINUTE: i64 = 60;
    CivilTime {
        year: year_of_the_era + era * 400 + i64::from(month <= 2),
        month,
        day,
        hour: second_of_the_day / SECONDS_PER_HOUR,
        minute: second_of_the_day % SECONDS_PER_HOUR / SECONDS_PER_MINUTE,
        second: second_of_the_day % SECONDS_PER_MINUTE,
    }
}

#[must_use]
fn convert_key_code_to_key(key: KeyCode) -> Option<egui::Key> {
    const KEYS_OF_THE_DEBUG_INTERFACE: [(KeyCode, egui::Key); 8] = [
        (KeyCode::Enter, egui::Key::Enter),
        (KeyCode::NumpadEnter, egui::Key::Enter),
        (KeyCode::Space, egui::Key::Space),
        (KeyCode::Escape, egui::Key::Escape),
        (KeyCode::ArrowUp, egui::Key::ArrowUp),
        (KeyCode::ArrowDown, egui::Key::ArrowDown),
        (KeyCode::Tab, egui::Key::Tab),
        (KeyCode::F12, egui::Key::F12),
    ];
    KEYS_OF_THE_DEBUG_INTERFACE
        .iter()
        .find(|(key_code, _)| *key_code == key)
        .map(|(_, key_of_the_interface)| *key_of_the_interface)
}

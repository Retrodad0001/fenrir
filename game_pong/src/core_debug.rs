//! The debug interface of pong: the panels of the entities and the performance, the colliders
//! over the field and the camera that zooms and drags over the world.

use fenrir_utils::graphics::{COLOR_COMPONENT_MAX, FRAME_FORMAT, FRAME_HISTORY_MAX, Gpu};
use fenrir_utils::math::{METER, convert_irect_to_frect};
use fenrir_utils::physics::{FRAMES_PER_SECOND, NANOSECONDS_PER_SECOND};
use fenrir_utils::types::{Camera2D, FColor, IRect};
use glam::{IVec2, Vec2};
use winit::keyboard::KeyCode;
use winit::window::Window;

use crate::core_game_info::{GameInfo, GameStatusKind, ScorerKind};
use crate::core_graphics::FrameTargets;
use crate::core_input::{InputCommand, InputEvent, MouseButtonKind};
use crate::core_rendering::{PIXELS_PER_METER, calculate_place_on_screen};
use crate::core_scenes::SceneKind;
use crate::scene_game::{SceneGameEvent, SceneGameSimulationState, SceneGameState};
use crate::scene_startup::SceneStartupState;

/// The state of the debug interface.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the debug interface keeps the switches of the Odin version"
)]
pub(crate) struct DebugInfo {
    /// Whether the debug interface has started.
    pub(crate) ui_started: bool,
    /// Whether the colliders are drawn over the field.
    pub(crate) colliders_visible: bool,
    /// Whether the checkbox of the colliders was clicked in the last frame.
    pub(crate) collisions_toggle_clicked: bool,
    /// Whether the player took the debug camera with the mouse.
    pub(crate) camera_taken: bool,
    /// The times of the last frames.
    pub(crate) frame_statistics: FrameStatistics,
    /// The camera of the debug view.
    pub(crate) debug_camera: Camera2D,
    /// The interface, or `None` when it has not started.
    pub(crate) interface: Option<DebugInterface>,
}

impl Default for DebugInfo {
    fn default() -> Self {
        Self {
            ui_started: false,
            colliders_visible: false,
            collisions_toggle_clicked: false,
            camera_taken: false,
            frame_statistics: FrameStatistics::default(),
            debug_camera: Camera2D {
                corner: IVec2::ZERO,
                zoom_factor: 0.0,
            },
            interface: None,
        }
    }
}

impl DebugInfo {
    /// Creates the state of the debug interface; it has started when the interface is there.
    #[must_use]
    pub(crate) const fn new(
        interface: Option<DebugInterface>,
        colliders_visible: bool,
        collisions_toggle_clicked: bool,
        camera_taken: bool,
        frame_statistics: FrameStatistics,
        debug_camera: Camera2D,
    ) -> Self {
        Self {
            ui_started: interface.is_some(),
            colliders_visible,
            collisions_toggle_clicked,
            camera_taken,
            frame_statistics,
            debug_camera,
            interface,
        }
    }
}

/// The egui context of the debug interface, its renderer and what it draws next.
pub(crate) struct DebugInterface {
    /// The egui context.
    pub(crate) context: egui::Context,
    /// The renderer of egui on the GPU.
    pub(crate) renderer: egui_wgpu::Renderer,
    /// The events of the window egui reads in its next frame.
    pub(crate) pending_events: Vec<egui::Event>,
    /// Where the pointer is, in points.
    pub(crate) pointer: egui::Pos2,
    /// The pixels of the output per point of the interface.
    pub(crate) pixels_per_point: f32,
    /// What the last frame of the interface draws, or `None` when it is drawn.
    pub(crate) draw_data: Option<DebugDrawData>,
}

/// The shapes and the textures of a frame of the debug interface.
pub(crate) struct DebugDrawData {
    /// The shapes, cut into triangles.
    pub(crate) primitives: Vec<egui::ClippedPrimitive>,
    /// The textures that change, applied before painting.
    pub(crate) textures_set: Vec<(egui::TextureId, egui::epaint::ImageDelta)>,
    /// The textures to free after painting.
    pub(crate) textures_free: Vec<egui::TextureId>,
    /// The size of the output and its pixels per point.
    pub(crate) screen_descriptor: egui_wgpu::ScreenDescriptor,
}

/// How long the ticks and the drawing of a frame took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct FrameDurations {
    /// How long the ticks of the frame took.
    pub(crate) tick_ns: u32,
    /// How long the drawing of the frame took.
    pub(crate) render_ns: u32,
}

impl FrameDurations {
    /// Returns how long the ticks and the drawing of the frame took together.
    #[must_use]
    pub(crate) const fn calculate_total_ns(self) -> u32 {
        self.tick_ns.saturating_add(self.render_ns)
    }
}

/// The times of the last frames and the frames of the last second.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FrameStatistics {
    /// How long the ticks and the drawing of the last frames took.
    pub(crate) frame_durations: [FrameDurations; FRAME_HISTORY_MAX],
    /// Where the next frame time is written.
    pub(crate) frame_duration_index: usize,
    /// The frames drawn in the last whole second.
    pub(crate) frames_per_second: u32,
    /// The frames drawn in this second.
    pub(crate) frames_drawn_in_the_second: u32,
    /// When this second started.
    pub(crate) ticks_ns_second_start: u64,
}

impl Default for FrameStatistics {
    fn default() -> Self {
        Self {
            frame_durations: [FrameDurations::default(); FRAME_HISTORY_MAX],
            frame_duration_index: 0,
            frames_per_second: 0,
            frames_drawn_in_the_second: 0,
            ticks_ns_second_start: 0,
        }
    }
}

/// The parts of the game the panel of the entities shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct GameStateOfPanel {
    /// The level.
    level: i32,
    /// The wins of the player at this level.
    wins: i32,
    /// The goals of the player.
    goals_player: i32,
    /// The goals of the ai.
    goals_ai: i32,
    /// Whether the game is played, paused or lost.
    status: GameStatusKind,
    /// Who scored the goal of the last tick.
    scorer: ScorerKind,
}

/// A mark at the side of the graph of the performance panel: a share of a frame, its text and its
/// line across the graph.
#[derive(Clone, Copy, Debug, PartialEq)]
struct GraphMark {
    /// The share of a frame the mark stands for.
    share: f32,
    /// The text left of the graph.
    text: &'static str,
    /// Where the text is anchored to the mark.
    anchor: egui::Align2,
    /// The color of the line across the graph.
    line_color: FColor,
}

/// Builds a frame of the debug interface. While it is shown, it shows the panels and the colliders
/// and returns the camera of the debug view; else it returns the camera it was given.
#[must_use]
pub(crate) fn build_frame_of_debug_interface(
    game: &mut GameInfo<'_>,
    camera: Camera2D,
    projection_size: IVec2,
) -> Camera2D {
    let game_state_of_the_panel = GameStateOfPanel {
        level: game.level,
        wins: game.wins,
        goals_player: game.goals_player,
        goals_ai: game.goals_ai,
        status: game.status,
        scorer: game.scorer,
    };
    let pixels_per_point =
        read_pixels_per_point_of_window(game.render_configuration.window.as_deref());
    let frame_size = game.renderer.frame_size;
    let debug_enabled = game.debug_enabled;
    let current_scene = game.current_scene.as_ref();
    let debug_info = &mut game.debug_info;
    if !debug_info.ui_started {
        return camera;
    }

    let Some(interface) = debug_info.interface.as_mut() else {
        return camera;
    };

    interface.pixels_per_point = pixels_per_point;
    let size_in_pixels = [
        u32::try_from(frame_size.x).unwrap_or(0),
        u32::try_from(frame_size.y).unwrap_or(0),
    ];
    let display_size = frame_size.as_vec2() / pixels_per_point;
    let mut raw_input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(display_size.x, display_size.y),
        )),
        events: std::mem::take(&mut interface.pending_events),
        ..egui::RawInput::default()
    };
    if let Some(viewport) = raw_input.viewports.get_mut(&egui::ViewportId::ROOT) {
        viewport.native_pixels_per_point = Some(pixels_per_point);
    }
    interface.context.begin_pass(raw_input);

    let result = if debug_enabled {
        let scene_game_state = match current_scene {
            Some(SceneKind::Game(scene_state)) => Some(scene_state.as_ref()),
            Some(SceneKind::Startup(_)) | None => None,
        };
        if !debug_info.camera_taken {
            debug_info.debug_camera = camera;
            if let Some(scene_state) = scene_game_state
                && debug_info.colliders_visible
            {
                debug_info.debug_camera =
                    calculate_camera_around_colliders(&scene_state.world_state, projection_size)
                        .unwrap_or(camera);
            }
        }

        if show_entities_panel(
            &interface.context,
            debug_info.colliders_visible,
            current_scene,
            game_state_of_the_panel,
        ) {
            debug_info.collisions_toggle_clicked = true;
        }
        show_performance_panel(
            &interface.context,
            &debug_info.frame_statistics,
            current_scene,
            display_size,
        );

        if let Some(scene_state) = scene_game_state
            && debug_info.colliders_visible
        {
            draw_colliders_on_debug_overlay(
                &interface.context,
                &scene_state.world_state,
                debug_info.debug_camera,
                display_size / projection_size.as_vec2(),
            );
        }

        debug_info.debug_camera
    } else {
        camera
    };

    let mut full_output = interface.context.end_pass();
    let primitives = interface
        .context
        .tessellate(full_output.shapes, full_output.pixels_per_point);
    interface.draw_data = Some(create_debug_draw_data(
        interface.draw_data.take(),
        primitives,
        &mut full_output.textures_delta,
        egui_wgpu::ScreenDescriptor {
            size_in_pixels,
            pixels_per_point: full_output.pixels_per_point,
        },
    ));

    result
}

/// Returns the camera that shows every collider of the world with a margin around them, or
/// `None` when the colliders take no space.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "the corner of a camera is a whole pixel of the projection"
)]
pub(crate) fn calculate_camera_around_colliders(
    world_state: &SceneGameSimulationState,
    projection_size: IVec2,
) -> Option<Camera2D> {
    let mut bounds_min = Vec2::new(f32::MAX, f32::MAX);
    let mut bounds_max = Vec2::new(-f32::MAX, -f32::MAX);
    for collider in list_box_colliders_of_world(world_state) {
        let frect = convert_irect_to_frect(collider, METER / PIXELS_PER_METER);
        bounds_min = bounds_min.min(Vec2::new(frect.x, frect.y));
        bounds_max = bounds_max.max(Vec2::new(frect.x + frect.w, frect.y + frect.h));
    }

    const COLLIDER_VIEW_MARGIN: f32 = 40.0;
    let size = bounds_max - bounds_min + 2.0 * COLLIDER_VIEW_MARGIN;
    if size.x <= 0.0 || size.y <= 0.0 {
        return None;
    }

    let projection = projection_size.as_vec2();
    let zoom = (projection.x / size.x).min(projection.y / size.y);
    let corner = (bounds_min + bounds_max) / 2.0 - projection / 2.0 / zoom;
    let corner = corner.round();

    Some(Camera2D::new(
        IVec2::new(corner.x as i32, corner.y as i32),
        zoom,
    ))
}

/// Returns the share of a frame a duration takes.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "a frame time in nanoseconds keeps enough precision in f32 to draw it"
)]
pub(crate) fn calculate_share_of_a_frame(duration_ns: u32) -> f32 {
    duration_ns as f32 * FRAMES_PER_SECOND as f32 / NANOSECONDS_PER_SECOND as f32
}

/// Returns the height in the graph of a share of a frame: two frames at the top, none at the
/// bottom.
#[must_use]
#[expect(
    clippy::suboptimal_flops,
    reason = "the height is added and multiplied apart, which rounds as the Odin version does"
)]
pub(crate) fn calculate_y_of_share_in_graph(y: f32, height: f32, share_of_a_frame: f32) -> f32 {
    const SHARE_AT_THE_TOP: f32 = 2.0;
    y + height - (share_of_a_frame / SHARE_AT_THE_TOP).clamp(0.0, 1.0) * height
}

/// Creates what a frame of the debug interface draws, with the texture changes of the frame of
/// egui behind the texture changes of the frame not drawn yet, so the egui deltas are empty.
#[must_use]
pub(crate) fn create_debug_draw_data(
    draw_data_not_drawn: Option<DebugDrawData>,
    primitives: Vec<egui::ClippedPrimitive>,
    textures_delta: &mut egui::TexturesDelta,
    screen_descriptor: egui_wgpu::ScreenDescriptor,
) -> DebugDrawData {
    let (mut textures_set, mut textures_free) = draw_data_not_drawn
        .map_or_default(|draw_data| (draw_data.textures_set, draw_data.textures_free));
    textures_set.extend(
        std::mem::take(&mut textures_delta.set)
            .into_iter()
            .flat_map(|(id, image_deltas)| {
                image_deltas
                    .into_iter()
                    .map(move |image_delta| (id, image_delta))
            }),
    );
    textures_free.extend(std::mem::take(&mut textures_delta.free));

    DebugDrawData {
        primitives,
        textures_set,
        textures_free,
        screen_descriptor,
    }
}

/// Returns the label of a frame time: its name, its milliseconds and its share of a frame.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "a frame time in nanoseconds keeps enough precision in f32 to show it"
)]
pub(crate) fn determine_frame_time_text_based_on_duration(name: &str, duration_ns: u32) -> String {
    const NANOSECONDS_PER_MILLISECOND: f32 = 1_000_000.0;
    const PERCENT_PER_FRAME: f32 = 100.0;
    format!(
        "frame time {name} {:.3} ms, {:.1}%",
        duration_ns as f32 / NANOSECONDS_PER_MILLISECOND,
        calculate_share_of_a_frame(duration_ns) * PERCENT_PER_FRAME
    )
}

/// Draws the colliders of the world under the debug camera behind the panels.
#[expect(
    clippy::cast_precision_loss,
    reason = "the world is far below the size where f32 loses its units"
)]
pub(crate) fn draw_colliders_on_debug_overlay(
    context: &egui::Context,
    world_state: &SceneGameSimulationState,
    debug_camera: Camera2D,
    scale_to_display: Vec2,
) {
    let painter = context.layer_painter(egui::LayerId::background());

    const COLLIDER_COLOR: FColor = FColor {
        r: 1.0,
        g: 0.15,
        b: 0.15,
        a: 0.9,
    };
    const COLLIDER_THICKNESS: f32 = 2.0;
    let stroke = egui::Stroke::new(
        COLLIDER_THICKNESS,
        convert_fcolor_to_color32(COLLIDER_COLOR),
    );
    for collider in list_box_colliders_of_world(world_state) {
        let place = calculate_place_on_screen(
            convert_irect_to_frect(collider, METER / PIXELS_PER_METER),
            debug_camera,
        );
        let _shape = painter.rect_stroke(
            egui::Rect::from_min_max(
                egui::pos2(place.x * scale_to_display.x, place.y * scale_to_display.y),
                egui::pos2(
                    (place.x + place.w) * scale_to_display.x,
                    (place.y + place.h) * scale_to_display.y,
                ),
            ),
            0.0,
            stroke,
            egui::StrokeKind::Middle,
        );
    }

    let unit = (METER / PIXELS_PER_METER) as f32;
    let center_of_the_ball = (world_state.ball.collider.center.as_vec2() / unit
        - debug_camera.corner.as_vec2())
        * debug_camera.zoom_factor
        * scale_to_display;
    let _shape = painter.circle_stroke(
        egui::pos2(center_of_the_ball.x, center_of_the_ball.y),
        world_state.ball.collider.radius as f32 / unit
            * debug_camera.zoom_factor
            * scale_to_display.x,
        stroke,
    );
}

/// Draws the last frame of the debug interface onto the output of the frame.
///
/// Returns the command buffers egui needs before the commands of the frame.
#[must_use]
pub(crate) fn draw_debug_interface_pass(
    frame_targets: &mut FrameTargets,
    gpu: &Gpu,
    debug_info: &mut DebugInfo,
) -> Vec<wgpu::CommandBuffer> {
    let Some(interface) = debug_info.interface.as_mut() else {
        return Vec::new();
    };
    let Some(draw_data) = interface.draw_data.take() else {
        return Vec::new();
    };

    for (id, image_delta) in &draw_data.textures_set {
        interface
            .renderer
            .update_texture(&gpu.device, &gpu.queue, *id, image_delta);
    }

    let result = interface.renderer.update_buffers(
        &gpu.device,
        &gpu.queue,
        &mut frame_targets.command_buffer,
        &draw_data.primitives,
        &draw_data.screen_descriptor,
    );

    if !draw_data.primitives.is_empty() {
        let mut debug_interface_pass = frame_targets
            .command_buffer
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("pong debug interface"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &frame_targets.output_texture,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            })
            .forget_lifetime();
        interface.renderer.render(
            &mut debug_interface_pass,
            &draw_data.primitives,
            &draw_data.screen_descriptor,
        );
    }

    for id in &draw_data.textures_free {
        interface.renderer.free_texture(id);
    }

    result
}

/// Returns the colliders of the world that are boxes: the walls and the paddles.
#[must_use]
pub(crate) const fn list_box_colliders_of_world(
    world_state: &SceneGameSimulationState,
) -> [IRect; 6] {
    [
        world_state.wall_above,
        world_state.wall_below,
        world_state.wall_left,
        world_state.wall_right,
        world_state.player_paddle.collider,
        world_state.ai_paddle.collider,
    ]
}

/// Returns the debug camera after a turn of the mouse wheel, which zooms around the pointer, and
/// a drag of the mouse.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "the corner of a camera is a whole pixel of the projection"
)]
pub(crate) fn move_camera_of_debug_view(
    debug_camera: Camera2D,
    wheel_notches: f32,
    drag: Vec2,
    pointer: Vec2,
) -> Camera2D {
    const ZOOM_MAX: f32 = 4.0;
    const ZOOM_MIN: f32 = 0.25;
    const ZOOM_STEP: f32 = 1.25;
    let zoom = (debug_camera.zoom_factor * ZOOM_STEP.powf(wheel_notches)).clamp(ZOOM_MIN, ZOOM_MAX);
    let corner_dragged = debug_camera.corner.as_vec2() - drag / debug_camera.zoom_factor;
    let corner_zoomed = corner_dragged + pointer / debug_camera.zoom_factor - pointer / zoom;
    let corner = corner_zoomed.round();

    Camera2D::new(IVec2::new(corner.x as i32, corner.y as i32), zoom)
}

/// Shows or hides the debug interface when the command asks for it.
pub(crate) fn process_command_of_debug_interface(
    debug_enabled: &mut bool,
    debug_info: &mut DebugInfo,
    command: InputCommand,
) {
    if !debug_info.ui_started || command != InputCommand::RequestDebugOnOff {
        return;
    }

    *debug_enabled = !*debug_enabled;
    debug_info.camera_taken = false;
}

/// Runs a command of the debug view: shows or hides the colliders, or drags or zooms the debug
/// camera, which the player then takes.
pub(crate) fn process_command_of_debug_view(
    debug_info: &mut DebugInfo,
    command: InputCommand,
    wheel_notches: f32,
    drag: Vec2,
    pointer: Vec2,
) {
    if command == InputCommand::DebugToggleCollisionsOnOff {
        debug_info.colliders_visible = !debug_info.colliders_visible;
    } else if command == InputCommand::DebugMouseDrag {
        debug_info.camera_taken = true;
        debug_info.debug_camera =
            move_camera_of_debug_view(debug_info.debug_camera, 0.0, drag, pointer);
    } else if matches!(
        command,
        InputCommand::DebugMouseZoomIn | InputCommand::DebugMouseZoomOut
    ) {
        debug_info.camera_taken = true;
        debug_info.debug_camera =
            move_camera_of_debug_view(debug_info.debug_camera, wheel_notches, Vec2::ZERO, pointer);
    }
}

/// Passes an event of the window on to the debug interface.
///
/// Returns whether the debug interface takes the event: a click while it is shown or while the
/// pointer is over it.
#[must_use]
pub(crate) fn process_event_of_debug_interface(
    debug_info: &mut DebugInfo,
    debug_enabled: bool,
    event: InputEvent,
) -> bool {
    if !debug_info.ui_started {
        return false;
    }

    let Some(interface) = debug_info.interface.as_mut() else {
        return false;
    };

    pass_event_on_to_debug_interface(interface, event);
    let mouse_taken = debug_enabled || interface.context.egui_wants_pointer_input();

    mouse_taken && matches!(event, InputEvent::MouseButtonDown { .. })
}

/// Returns the pixels of the output per point of the debug interface: the scale of the window, or
/// 1 without a window.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "a scale factor of a window is a small number that f32 holds"
)]
pub(crate) fn read_pixels_per_point_of_window(window: Option<&Window>) -> f32 {
    window.map_or(1.0, |window| window.scale_factor() as f32)
}

/// Writes the times of a frame to the statistics, and counts the frames of every second.
pub(crate) fn store_durations_of_frame(
    frame_statistics: &mut FrameStatistics,
    ticks_ns_tick_start: u64,
    ticks_ns_render_start: u64,
    ticks_ns_render_end: u64,
) {
    let index = frame_statistics.frame_duration_index;
    if let Some(frame_durations) = frame_statistics.frame_durations.get_mut(index) {
        frame_durations.tick_ns =
            u32::try_from(ticks_ns_render_start.saturating_sub(ticks_ns_tick_start))
                .unwrap_or(u32::MAX);
        frame_durations.render_ns =
            u32::try_from(ticks_ns_render_end.saturating_sub(ticks_ns_render_start))
                .unwrap_or(u32::MAX);
    }
    frame_statistics.frame_duration_index = (index + 1) % FRAME_HISTORY_MAX;

    frame_statistics.frames_drawn_in_the_second += 1;
    if ticks_ns_render_end.saturating_sub(frame_statistics.ticks_ns_second_start)
        >= NANOSECONDS_PER_SECOND.unsigned_abs()
    {
        frame_statistics.frames_per_second = frame_statistics.frames_drawn_in_the_second;
        frame_statistics.frames_drawn_in_the_second = 0;
        frame_statistics.ticks_ns_second_start = ticks_ns_render_end;
    }
}

/// Starts the debug interface on the GPU of the game, drawn into the final frame texture.
///
/// Returns `None` when the game has no GPU.
#[must_use]
pub(crate) fn try_start_debug_interface(
    window: Option<&Window>,
    gpu_device: Option<&Gpu>,
) -> Option<DebugInterface> {
    let Some(gpu) = gpu_device else {
        tracing::warn!("pong | starting the debug interface failed, the game runs without it");
        return None;
    };

    let context = egui::Context::default();
    context.set_visuals(egui::Visuals::dark());
    let renderer = egui_wgpu::Renderer::new(
        &gpu.device,
        FRAME_FORMAT,
        egui_wgpu::RendererOptions::default(),
    );

    tracing::debug!("pong | the debug interface has started");

    Some(DebugInterface {
        context,
        renderer,
        pending_events: Vec::new(),
        pointer: egui::Pos2::ZERO,
        pixels_per_point: read_pixels_per_point_of_window(window),
        draw_data: None,
    })
}

/// Returns a color of the game as a color of egui, each channel rounded and clamped to a byte.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "a color channel is clamped to a byte before the cast"
)]
fn convert_fcolor_to_color32(color: FColor) -> egui::Color32 {
    let to_byte = |channel: f32| {
        u8::try_from(
            (channel * COLOR_COMPONENT_MAX)
                .round()
                .clamp(0.0, COLOR_COMPONENT_MAX) as i32,
        )
        .unwrap_or(u8::MAX)
    };

    egui::Color32::from_rgba_unmultiplied(
        to_byte(color.r),
        to_byte(color.g),
        to_byte(color.b),
        to_byte(color.a),
    )
}

/// Returns the name the entities panel shows for a status of the game.
#[must_use]
const fn determine_name_of_game_status(status: GameStatusKind) -> &'static str {
    match status {
        GameStatusKind::Playing => "PLAYING",
        GameStatusKind::Paused => "PAUSED",
        GameStatusKind::Lost => "LOST",
    }
}

/// Returns the name the entities panel shows for the scorer of a goal.
#[must_use]
const fn determine_name_of_scorer(scorer: ScorerKind) -> &'static str {
    match scorer {
        ScorerKind::None => "NONE",
        ScorerKind::Player => "PLAYER",
        ScorerKind::Ai => "AI",
    }
}

/// Returns the key of egui for a key code, or `None` when the debug interface does not use the
/// key.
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

/// Turns an input event into an event of egui and queues it for the next frame of the debug
/// interface. It keeps the last pointer position in points, and drops keys the interface does not
/// use.
fn pass_event_on_to_debug_interface(interface: &mut DebugInterface, event: InputEvent) {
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

/// Shows the panel of the entities: the state of the game, the ball and the paddles of the game
/// scene, and the checkbox of the colliders. Returns whether the checkbox was clicked.
#[must_use]
fn show_entities_panel(
    context: &egui::Context,
    colliders_visible: bool,
    current_scene: Option<&SceneKind>,
    game_state: GameStateOfPanel,
) -> bool {
    let mut result = false;

    const ENTITY_PANEL_WIDTH: f32 = 680.0;
    let _response = egui::Window::new("pong entities")
        .fixed_pos(egui::pos2(0.0, 0.0))
        .default_width(ENTITY_PANEL_WIDTH)
        .default_open(false)
        .show(context, |ui| {
            let _game_state_shown = egui::CollapsingHeader::new("game state")
                .default_open(true)
                .show(ui, |ui| {
                    let _level = ui.label(format!("level {}", game_state.level));
                    let _wins = ui.label(format!("wins {}", game_state.wins));
                    let _goals_player =
                        ui.label(format!("goals player {}", game_state.goals_player));
                    let _goals_ai = ui.label(format!("goals ai {}", game_state.goals_ai));
                    let _status = ui.label(format!(
                        "status {}",
                        determine_name_of_game_status(game_state.status)
                    ));
                    let _scorer = ui.label(format!(
                        "scorer {}",
                        determine_name_of_scorer(game_state.scorer)
                    ));
                });

            if let Some(SceneKind::Game(scene_state)) = current_scene {
                let world_state = &scene_state.world_state;
                let _world_shown = egui::CollapsingHeader::new("world")
                    .default_open(true)
                    .show(ui, |ui| {
                        let ball = world_state.ball;
                        let player_paddle = world_state.player_paddle;
                        let ai_paddle = world_state.ai_paddle;
                        let _ball_collider = ui.label(format!(
                            "ball collider {} {} {}",
                            ball.collider.center.x, ball.collider.center.y, ball.collider.radius
                        ));
                        let _ball_velocity = ui.label(format!(
                            "ball velocity {} {}",
                            ball.velocity.x, ball.velocity.y
                        ));
                        let _ball_speed = ui.label(format!("ball speed {}", ball.current_speed));
                        let _player_collider = ui.label(format!(
                            "player paddle collider {} {} {} {}",
                            player_paddle.collider.x,
                            player_paddle.collider.y,
                            player_paddle.collider.w,
                            player_paddle.collider.h
                        ));
                        let _player_velocity = ui.label(format!(
                            "player paddle velocity {} {}",
                            player_paddle.velocity.x, player_paddle.velocity.y
                        ));
                        let _player_speed =
                            ui.label(format!("player paddle speed {}", player_paddle.speed));
                        let _ai_collider = ui.label(format!(
                            "ai paddle collider {} {} {} {}",
                            ai_paddle.collider.x,
                            ai_paddle.collider.y,
                            ai_paddle.collider.w,
                            ai_paddle.collider.h
                        ));
                        let _ai_velocity = ui.label(format!(
                            "ai paddle velocity {} {}",
                            ai_paddle.velocity.x, ai_paddle.velocity.y
                        ));
                        let _ai_speed = ui.label(format!("ai paddle speed {}", ai_paddle.speed));
                    });
            }

            let _view_shown =
                egui::CollapsingHeader::new("view")
                    .default_open(true)
                    .show(ui, |ui| {
                        let mut colliders_shown = colliders_visible;
                        result = ui.checkbox(&mut colliders_shown, "colliders").clicked();
                    });
        });

    result
}

/// Shows the panel of the performance at the top right: the scene, the frames per second, the
/// size of the world state, the frame times of the last frame and a graph of the frame times of
/// the last frames.
#[expect(
    clippy::cast_precision_loss,
    reason = "the frame history and the graph are a few hundred points"
)]
#[expect(
    clippy::too_many_lines,
    reason = "the panel is shown in one place, as the Odin version did"
)]
#[expect(
    clippy::suboptimal_flops,
    reason = "the points of the graph are added and multiplied apart, which rounds as the Odin version does"
)]
fn show_performance_panel(
    context: &egui::Context,
    frame_statistics: &FrameStatistics,
    current_scene: Option<&SceneKind>,
    display_size: Vec2,
) {
    const PERFORMANCE_PANEL_WIDTH: f32 = 420.0;
    let _response = egui::Window::new("pong performance")
        .pivot(egui::Align2::RIGHT_TOP)
        .fixed_pos(egui::pos2(display_size.x, 0.0))
        .default_width(PERFORMANCE_PANEL_WIDTH)
        .default_open(false)
        .show(context, |ui| {
            let (scene_name, bytes_of_the_world_state) = match current_scene {
                None => ("none", 0),
                Some(SceneKind::Startup(_)) => ("startup", size_of::<SceneStartupState>()),
                Some(SceneKind::Game(scene_state)) => (
                    "game",
                    size_of::<SceneGameState>()
                        + scene_state.world_state.events.capacity() * size_of::<SceneGameEvent>(),
                ),
            };

            let _scene = ui.label(format!("scene {scene_name}"));
            let _fps = ui.label(format!("fps {}", frame_statistics.frames_per_second));

            const BYTES_PER_KILOBYTE: f32 = 1024.0;
            let _world_state = ui.label(format!(
                "world state {:.1} KB",
                bytes_of_the_world_state as f32 / BYTES_PER_KILOBYTE
            ));

            let newest =
                (frame_statistics.frame_duration_index + FRAME_HISTORY_MAX - 1) % FRAME_HISTORY_MAX;
            let newest_durations = frame_statistics
                .frame_durations
                .get(newest)
                .copied()
                .unwrap_or_default();
            let render_color = create_color_of_bytes(250.0, 170.0, 60.0, COLOR_COMPONENT_MAX);
            let tick_color = create_color_of_bytes(66.0, 150.0, 250.0, COLOR_COMPONENT_MAX);
            let total_color = create_color_of_bytes(180.0, 90.0, 240.0, COLOR_COMPONENT_MAX);
            let labels = [
                (
                    determine_frame_time_text_based_on_duration("tick", newest_durations.tick_ns),
                    tick_color,
                ),
                (
                    determine_frame_time_text_based_on_duration(
                        "render",
                        newest_durations.render_ns,
                    ),
                    render_color,
                ),
                (
                    determine_frame_time_text_based_on_duration(
                        "total",
                        newest_durations.calculate_total_ns(),
                    ),
                    total_color,
                ),
            ];
            let _labels = ui.horizontal_wrapped(|ui| {
                for (label, color) in labels {
                    let _label = ui.colored_label(convert_fcolor_to_color32(color), label);
                }
            });

            let area_width = ui.available_width();

            const GRAPH_HEIGHT: f32 = 80.0;
            let (area, _area_response) =
                ui.allocate_exact_size(egui::vec2(area_width, GRAPH_HEIGHT), egui::Sense::hover());
            let painter = ui.painter_at(area);

            const LABEL_MARGIN: f32 = 36.0;
            let graph = egui::Rect::from_min_size(
                egui::pos2(area.min.x + LABEL_MARGIN, area.min.y),
                egui::vec2((area_width - LABEL_MARGIN).max(0.0), GRAPH_HEIGHT),
            );
            let plot_background_color = create_color_of_bytes(0.0, 0.0, 0.0, 160.0);
            let _background =
                painter.rect_filled(graph, 0.0, convert_fcolor_to_color32(plot_background_color));

            let grid_color = create_color_of_bytes(160.0, 160.0, 160.0, 60.0);
            let mark_text_color = create_color_of_bytes(160.0, 160.0, 160.0, COLOR_COMPONENT_MAX);
            let graph_marks = [
                GraphMark {
                    share: 0.0,
                    text: "0%",
                    anchor: egui::Align2::RIGHT_BOTTOM,
                    line_color: FColor::new(0.0, 0.0, 0.0, 0.0),
                },
                GraphMark {
                    share: 0.5,
                    text: "50%",
                    anchor: egui::Align2::RIGHT_CENTER,
                    line_color: grid_color,
                },
                GraphMark {
                    share: 1.0,
                    text: "100%",
                    anchor: egui::Align2::RIGHT_CENTER,
                    line_color: create_color_of_bytes(230.0, 60.0, 60.0, COLOR_COMPONENT_MAX),
                },
                GraphMark {
                    share: 1.5,
                    text: "150%",
                    anchor: egui::Align2::RIGHT_CENTER,
                    line_color: grid_color,
                },
                GraphMark {
                    share: 2.0,
                    text: "200%",
                    anchor: egui::Align2::RIGHT_TOP,
                    line_color: grid_color,
                },
            ];
            for graph_mark in graph_marks {
                let y_of_the_share_in_the_graph =
                    calculate_y_of_share_in_graph(graph.min.y, graph.height(), graph_mark.share);

                const MARK_FONT_SIZE: f32 = 11.0;
                const MARK_GAP: f32 = 4.0;
                let _text = painter.text(
                    egui::pos2(graph.min.x - MARK_GAP, y_of_the_share_in_the_graph),
                    graph_mark.anchor,
                    graph_mark.text,
                    egui::FontId::proportional(MARK_FONT_SIZE),
                    convert_fcolor_to_color32(mark_text_color),
                );
                let _line = painter.line_segment(
                    [
                        egui::pos2(graph.min.x, y_of_the_share_in_the_graph),
                        egui::pos2(graph.max.x, y_of_the_share_in_the_graph),
                    ],
                    egui::Stroke::new(1.0, convert_fcolor_to_color32(graph_mark.line_color)),
                );
            }

            let step = graph.width() / (FRAME_HISTORY_MAX - 1) as f32;
            type ReadDurationNs = fn(FrameDurations) -> u32;
            let series: [(ReadDurationNs, FColor); 3] = [
                (FrameDurations::calculate_total_ns, total_color),
                (|frame_durations| frame_durations.render_ns, render_color),
                (|frame_durations| frame_durations.tick_ns, tick_color),
            ];
            for (read_duration_ns, color) in series {
                let points: Vec<egui::Pos2> = (0..FRAME_HISTORY_MAX)
                    .map(|sample| {
                        let duration_ns = frame_statistics
                            .frame_durations
                            .get(
                                (frame_statistics.frame_duration_index + sample)
                                    % FRAME_HISTORY_MAX,
                            )
                            .copied()
                            .map_or(0, read_duration_ns);
                        egui::pos2(
                            graph.min.x + step * sample as f32,
                            calculate_y_of_share_in_graph(
                                graph.min.y,
                                graph.height(),
                                calculate_share_of_a_frame(duration_ns),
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

/// Returns a color of channels given as bytes, from 0 to `COLOR_COMPONENT_MAX`.
#[must_use]
fn create_color_of_bytes(red: f32, green: f32, blue: f32, alpha: f32) -> FColor {
    FColor::new(
        red / COLOR_COMPONENT_MAX,
        green / COLOR_COMPONENT_MAX,
        blue / COLOR_COMPONENT_MAX,
        alpha / COLOR_COMPONENT_MAX,
    )
}

#[cfg(test)]
#[path = "core_debug_tests.rs"]
mod tests;

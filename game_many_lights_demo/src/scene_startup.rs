//! The startup scene: the title of the demo and the start item.

use std::collections::VecDeque;

use fenrir_utils::graphics::{Gpu, SpriteInstance};
use fenrir_utils::types::{Camera2D, FColor};
use glam::{IVec2, Mat4, Vec2};

use crate::core_graphics::{Glyph, OverlayPipeline, Renderer, SurfaceOfWindow, UniformSlotKind};
use crate::core_input::InputCommand;
use crate::core_rendering::{
    acquire_gpu_frame, calculate_place_of_centered_text, calculate_view_projection,
    convert_fcolor_to_wgpu_color, copy_output_to_swapchain_and_submit, draw_text,
    read_uniform_slot, run_overlay_pass, upload_lists_of_overlay_pass,
};
use crate::shaders::{ShaderSpriteFragment, ShaderSpriteVertex};

/// The state of the startup scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SceneStartupState {
    /// Whether the pointer is on the start item.
    pub(crate) start_hovered: bool,
}

impl SceneStartupState {
    /// Creates the state of the startup scene, with the start item not hovered.
    #[must_use]
    pub(crate) const fn new() -> Self {
        Self {
            start_hovered: false,
        }
    }
}

/// The look of the startup scene.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct SceneStartupLook {
    /// The title of the demo.
    pub(crate) title: &'static str,
    /// The color of the title.
    pub(crate) title_color: FColor,
    /// Where the title lies on the projection.
    pub(crate) title_y: f32,
    /// The text of the start item.
    pub(crate) start_text: &'static str,
    /// The color of the start item that is not hovered.
    pub(crate) start_color: FColor,
    /// The color of the hovered start item.
    pub(crate) start_hovered_color: FColor,
}

impl SceneStartupLook {
    /// Creates the look of the startup scene.
    #[must_use]
    pub(crate) const fn new(
        title: &'static str,
        title_color: FColor,
        title_y: f32,
        start_text: &'static str,
        start_color: FColor,
        start_hovered_color: FColor,
    ) -> Self {
        Self {
            title,
            title_color,
            title_y,
            start_text,
            start_color,
            start_hovered_color,
        }
    }
}

/// What a tick of the startup scene asks of the demo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SceneStartupOutcome {
    /// Whether the player chose to start the demo.
    pub(crate) start_chosen: bool,
}

impl SceneStartupOutcome {
    /// Creates the outcome of a tick of the startup scene.
    #[must_use]
    pub(crate) const fn new(start_chosen: bool) -> Self {
        Self { start_chosen }
    }
}

/// Returns the color of the start item: the hovered color when the pointer is on it.
#[must_use]
pub(crate) const fn determine_start_item_color_based_on_hover(
    start_hovered: bool,
    start_color: FColor,
    start_hovered_color: FColor,
) -> FColor {
    if start_hovered {
        return start_hovered_color;
    }

    start_color
}

/// Adds the glyphs of the title and of the start item to the glyphs of the frame.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn scene_startup_draw(
    glyph_instances: &mut Vec<SpriteInstance>,
    layer_size: IVec2,
    start_hovered: bool,
    look: &SceneStartupLook,
    font_page_line_height: f32,
    font_page_glyphs: &[Glyph],
    projection_size: IVec2,
    start_item_x: f32,
    start_item_y: f32,
) {
    let frect_title = calculate_place_of_centered_text(
        look.title,
        look.title_y,
        font_page_line_height,
        font_page_glyphs,
        projection_size,
    );
    draw_text(
        glyph_instances,
        look.title,
        Vec2::new(frect_title.x, frect_title.y),
        look.title_color,
        layer_size,
        font_page_glyphs,
    );

    draw_text(
        glyph_instances,
        look.start_text,
        Vec2::new(start_item_x, start_item_y),
        determine_start_item_color_based_on_hover(
            start_hovered,
            look.start_color,
            look.start_hovered_color,
        ),
        layer_size,
        font_page_glyphs,
    );
}

/// Draws the glyphs of the startup scene into the final frame texture, which it clears first, and
/// shows the frame.
pub(crate) fn scene_startup_render_frame(
    renderer: &mut Renderer,
    gpu_device: Option<&Gpu>,
    surface: Option<&SurfaceOfWindow>,
    output_clear_color: FColor,
    projection: Mat4,
    camera: Camera2D,
) {
    let Some(gpu_device) = gpu_device else {
        return;
    };

    let command_buffer =
        gpu_device
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("many_lights_demo startup frame"),
            });

    let (sprites_uploaded, glyphs_uploaded) =
        upload_lists_of_overlay_pass(gpu_device, &mut renderer.overlay);

    let mut gpu_frame = match acquire_gpu_frame(
        command_buffer,
        gpu_device,
        surface,
        renderer.frame_size,
        renderer.world.target.as_ref(),
        renderer.light.target.as_ref(),
        renderer.output_texture.as_ref(),
    ) {
        Ok(gpu_frame) => gpu_frame,
        Err(command_buffer) => {
            let _submission = gpu_device.queue.submit([command_buffer.finish()]);
            return;
        }
    };

    renderer.overlay.pipeline = OverlayPipeline {
        vertex_shader: ShaderSpriteVertex::new(calculate_view_projection(camera, projection)),
        fragment_shader: ShaderSpriteFragment {},
    };
    let bindings = renderer.bindings.as_ref();
    run_overlay_pass(
        &mut gpu_frame,
        &renderer.overlay,
        bindings.and_then(|bindings| bindings.atlas_bind_group.as_ref()),
        renderer.quad_geometry.as_ref(),
        wgpu::LoadOp::Clear(convert_fcolor_to_wgpu_color(output_clear_color)),
        sprites_uploaded,
        glyphs_uploaded,
        gpu_device,
        bindings.and_then(|bindings| read_uniform_slot(bindings, UniformSlotKind::OverlayVertex)),
    );

    copy_output_to_swapchain_and_submit(gpu_frame, gpu_device, surface);
}

/// Runs a tick of the startup scene: the start item is hovered while the pointer is on it, and
/// the demo starts when a key chooses it or it is clicked.
#[must_use]
pub(crate) fn scene_startup_update(
    start_hovered: &mut bool,
    commands: &VecDeque<InputCommand>,
) -> SceneStartupOutcome {
    let mut start_pointed = false;
    let mut start_chosen_by_key = false;
    let mut start_clicked = false;
    for command in commands {
        match command {
            InputCommand::SceneStartupStartMenuChosen => start_chosen_by_key = true,
            InputCommand::SceneStartupStartMenuPointed => start_pointed = true,
            InputCommand::SceneStartupStartMenuSelected => start_clicked = true,
            InputCommand::RequestPauseOnOff
            | InputCommand::QuitRequested
            | InputCommand::RequestCloseWindow
            | InputCommand::WindowResized => {}
        }
    }

    *start_hovered = start_pointed;
    let start_chosen = start_chosen_by_key || start_clicked;

    SceneStartupOutcome::new(start_chosen)
}

#[cfg(test)]
#[path = "scene_startup_integration_tests.rs"]
mod integration_tests;

#[cfg(test)]
#[path = "scene_startup_scene_tests.rs"]
mod scene_tests;

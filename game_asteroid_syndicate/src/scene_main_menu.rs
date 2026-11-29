//! The main menu: the title and start, the menu item that starts the play scene.

use std::collections::VecDeque;

use fenrir_utils::graphics::{Gpu, SpriteInstance, upload_to_instance_buffer};
use fenrir_utils::types::{Camera2D, FColor, FRect};
use glam::{IVec2, Mat4, Vec2};

use crate::core_graphics::UniformSlotKind;
use crate::core_graphics::{Glyph, Renderer, SpritePipeline, SurfaceOfWindow};
use crate::core_input::InputCommand;
use crate::core_rendering::{
    begin_frame, begin_pass_on_target, calculate_size_of_text, calculate_view_projection,
    draw_quads_of_list, draw_text, end_frame, read_uniform_slot,
};
use crate::shaders::ShaderSpriteVertex;

/// The text of start, the one menu item of the main menu.
pub(crate) const SCENE_MAIN_MENU_START_TEXT: &str = "start";
/// Where the title of the main menu lies.
pub(crate) const SCENE_MAIN_MENU_TITLE_Y: f32 = 260.0;

/// What the main menu asks of the game after a tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SceneMainMenuRequestKind {
    /// Nothing.
    #[default]
    None,
    /// The play scene starts.
    Play,
    /// The game quits.
    Quit,
}

/// What the main menu asks of the game after a tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SceneMainMenuResult {
    /// The request of the scene.
    pub(crate) request: SceneMainMenuRequestKind,
}

impl SceneMainMenuResult {
    /// Creates the result of a tick of the main menu.
    #[must_use]
    pub(crate) const fn new(request: SceneMainMenuRequestKind) -> Self {
        Self { request }
    }
}

/// Returns where start lies: centered, two spacings below the title.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "the projection and the menu are far below the size where f32 loses whole pixels"
)]
pub(crate) fn calculate_place_of_start_scene_main_menu(
    glyphs: &[Glyph],
    line_height: f32,
    projection_size: IVec2,
) -> FRect {
    const SCENE_MAIN_MENU_ITEM_SPACING: f32 = 90.0;
    #[expect(
        clippy::suboptimal_flops,
        reason = "the multiply and the add round apart, as in the Odin code"
    )]
    let y = SCENE_MAIN_MENU_TITLE_Y + 2.0 * SCENE_MAIN_MENU_ITEM_SPACING;
    let size_text = calculate_size_of_text(glyphs, line_height, SCENE_MAIN_MENU_START_TEXT);

    FRect::new(
        (projection_size.x as f32 - size_text.x) / 2.0,
        y,
        size_text.x,
        size_text.y,
    )
}

/// Adds the title and start, which is always the marked menu item, in the marked color, to the
/// glyphs of the frame.
#[expect(
    clippy::cast_precision_loss,
    reason = "the projection is far below the size where f32 loses whole pixels"
)]
pub(crate) fn scene_main_menu_draw(
    instances: &mut Vec<SpriteInstance>,
    layer_size: IVec2,
    glyphs: &[Glyph],
    line_height: f32,
    projection_size: IVec2,
) {
    const SCENE_MAIN_MENU_TITLE_TEXT: &str = "asteroid syndicate";
    let size_title = calculate_size_of_text(glyphs, line_height, SCENE_MAIN_MENU_TITLE_TEXT);

    const SCENE_MAIN_MENU_TITLE_COLOR: FColor = FColor {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };
    draw_text(
        instances,
        SCENE_MAIN_MENU_TITLE_TEXT,
        Vec2::new(
            (projection_size.x as f32 - size_title.x) / 2.0,
            SCENE_MAIN_MENU_TITLE_Y,
        ),
        SCENE_MAIN_MENU_TITLE_COLOR,
        layer_size,
        glyphs,
    );

    let place_start =
        calculate_place_of_start_scene_main_menu(glyphs, line_height, projection_size);

    const SCENE_MAIN_MENU_MARKED_COLOR: FColor = FColor {
        r: 1.0,
        g: 0.85,
        b: 0.35,
        a: 1.0,
    };
    draw_text(
        instances,
        SCENE_MAIN_MENU_START_TEXT,
        Vec2::new(place_start.x, place_start.y),
        SCENE_MAIN_MENU_MARKED_COLOR,
        layer_size,
        glyphs,
    );
}

/// Draws the glyphs of the main menu into the final frame texture, which it clears first, and
/// shows the frame.
pub(crate) fn scene_main_menu_render_frame(
    renderer: &mut Renderer,
    gpu_device: Option<&Gpu>,
    surface: Option<&SurfaceOfWindow>,
    frame_clear_color: FColor,
    projection: Mat4,
    camera: Camera2D,
) {
    let Some(gpu_device) = gpu_device else {
        return;
    };
    let Some(mut frame_targets) = begin_frame(
        renderer.frame_size,
        renderer.output_texture.as_ref(),
        gpu_device,
        surface,
    ) else {
        return;
    };

    let ui_glyphs_uploaded = upload_to_instance_buffer(
        gpu_device,
        &mut renderer.ui.glyphs_buffer,
        bytemuck::cast_slice(&renderer.ui.glyphs),
    );

    renderer.ui.pipeline = SpritePipeline {
        vertex_shader: ShaderSpriteVertex::new(calculate_view_projection(camera, projection)),
    };
    if let Some(bindings) = &renderer.bindings {
        let uniform_slot = read_uniform_slot(bindings, UniformSlotKind::Ui);
        let mut ui_pass = begin_pass_on_target(
            &mut frame_targets.command_buffer,
            &frame_targets.output_texture,
            frame_clear_color,
            renderer.ui.pipeline,
            &gpu_device.queue,
            uniform_slot,
        );
        if let Some(atlas_binding) = &bindings.atlas_bind_group
            && ui_glyphs_uploaded
            && !renderer.ui.glyphs.is_empty()
        {
            draw_quads_of_list(
                &mut ui_pass,
                atlas_binding,
                renderer.quad_geometry.as_ref(),
                renderer.ui.render_pipeline.as_ref(),
                uniform_slot,
                renderer.ui.glyphs_buffer.buffer.as_ref(),
                renderer.ui.glyphs.len(),
            );
        }
    }

    end_frame(frame_targets, gpu_device, surface);
}

/// Runs a tick of the main menu: chooses start with the choose key or a click on it, and asks
/// to quit on the back key.
#[must_use]
pub(crate) fn scene_main_menu_update(commands: &VecDeque<InputCommand>) -> SceneMainMenuResult {
    let mut quit_requested = false;
    let mut chosen = false;
    for command in commands {
        match command {
            InputCommand::KeyBack => quit_requested = true,
            InputCommand::KeyChoose | InputCommand::SceneMainMenuStartSelected => chosen = true,
            InputCommand::SceneMainMenuStartPointed
            | InputCommand::RequestCloseWindow
            | InputCommand::RequestPauseOnOff
            | InputCommand::WindowResized => {}
        }
    }

    if quit_requested {
        let result_of_the_quit = SceneMainMenuResult::new(SceneMainMenuRequestKind::Quit);
        return result_of_the_quit;
    }

    let request = if chosen {
        SceneMainMenuRequestKind::Play
    } else {
        SceneMainMenuRequestKind::None
    };

    SceneMainMenuResult::new(request)
}

#[cfg(test)]
#[path = "scene_main_menu_scene_tests.rs"]
mod scene_tests;

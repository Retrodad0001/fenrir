//! The scene after the last level is won: the message and the button that goes back to the
//! menu.

use std::collections::VecDeque;

use fenrir_utils::graphics::{Gpu, SpriteInstance, upload_to_instance_buffer};
use fenrir_utils::types::{Camera2D, FColor};
use glam::{IVec2, Mat4};
use winit::window::Window;

use crate::DebugInfo;
use crate::core_graphics::{Font, Renderer, SpritePipeline, SurfaceOfWindow};
use crate::core_input::InputCommand;
use crate::core_rendering::{
    FONT_COUNT, LoadOpKind, begin_frame, calculate_frect_of_screen,
    calculate_place_of_button_of_end_screen, calculate_view_projection, draw_debug_interface_pass,
    draw_end_screen, draw_ui_pass, end_frame,
};
use crate::shaders::ShaderSpriteVertex;

/// The state of the game won scene, which holds nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SceneGameWonState {}

/// The look of the game won scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SceneGameWonLook {
    /// The text of the button that goes back to the menu.
    pub(crate) go_to_menu_button_text: &'static str,
}

impl SceneGameWonLook {
    /// Creates the look of the game won scene.
    #[must_use]
    pub(crate) const fn new(go_to_menu_button_text: &'static str) -> Self {
        Self {
            go_to_menu_button_text,
        }
    }
}

/// What a tick of the game won scene asks of the game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SceneGameWonResult {
    /// Whether the game goes back to the menu.
    pub(crate) go_to_menu_requested: bool,
}

impl SceneGameWonResult {
    /// Creates the result of a tick of the game won scene.
    #[must_use]
    pub(crate) const fn new(go_to_menu_requested: bool) -> Self {
        Self {
            go_to_menu_requested,
        }
    }
}

/// Adds the sprites of the game won scene: the message and the button that goes back to the menu.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn scene_game_won_draw(
    ui_camera: &mut Camera2D,
    ui_sprites: &mut Vec<SpriteInstance>,
    layer_size: IVec2,
    background_color: FColor,
    menu_item_spacing: f32,
    marked_color: FColor,
    game_won_look: SceneGameWonLook,
    camera: Camera2D,
    projection_size: IVec2,
    fonts: &[Font; FONT_COUNT],
) {
    *ui_camera = camera;

    const GAME_WON_MESSAGE: &str = "GAME WON !!!!!";
    draw_end_screen(
        ui_sprites,
        background_color,
        marked_color,
        GAME_WON_MESSAGE,
        game_won_look.go_to_menu_button_text,
        calculate_place_of_button_of_end_screen(
            0,
            game_won_look.go_to_menu_button_text,
            menu_item_spacing,
            fonts,
            projection_size,
        ),
        calculate_frect_of_screen(projection_size),
        fonts,
        layer_size,
    );
}

/// Draws the frame of the game won scene: uploads the sprites of the interface and draws them
/// into the final frame texture, which it clears first, then the debug interface.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the GPU, the surface and the debug interface wgpu and egui need"
)]
pub(crate) fn scene_game_won_render_frame(
    renderer: &mut Renderer,
    gpu_device: Option<&Gpu>,
    window: Option<&Window>,
    mut surface: Option<&mut SurfaceOfWindow>,
    window_size_without_window: IVec2,
    frame_format: wgpu::TextureFormat,
    projection: Mat4,
    background_color: FColor,
    debug_interface_shown: bool,
    debug_info: &mut DebugInfo,
) {
    let Some(gpu_device) = gpu_device else {
        return;
    };

    let Some(mut frame_targets) = begin_frame(
        &mut renderer.world.target,
        &mut renderer.output_texture,
        &mut renderer.frame_size,
        gpu_device,
        window,
        surface.as_deref_mut(),
        window_size_without_window,
        frame_format,
    ) else {
        return;
    };

    let ui_sprites_uploaded = upload_to_instance_buffer(
        gpu_device,
        &mut renderer.ui.sprites_buffer,
        bytemuck::cast_slice(&renderer.ui.sprites),
    );

    renderer.ui.pipeline = SpritePipeline {
        vertex_shader: ShaderSpriteVertex::new(calculate_view_projection(
            renderer.ui.camera,
            projection,
        )),
    };
    draw_ui_pass(
        &mut frame_targets,
        &renderer.ui,
        renderer.quad_geometry.as_ref(),
        renderer.atlases.as_ref().map(|atlases| &atlases.texture),
        renderer.sampler.as_ref(),
        background_color,
        LoadOpKind::Clear,
        ui_sprites_uploaded,
        gpu_device,
        renderer.bindings.as_ref(),
    );

    draw_debug_interface_pass(
        &mut frame_targets,
        debug_interface_shown,
        gpu_device,
        debug_info,
    );

    end_frame(
        frame_targets,
        renderer.frame_size,
        gpu_device,
        surface.as_deref(),
    );
}

/// Runs a tick of the game won scene: a key that chooses or the button goes back to the menu.
#[must_use]
pub(crate) fn scene_game_won_update(commands: &VecDeque<InputCommand>) -> SceneGameWonResult {
    let mut choose_requested = false;
    let mut go_to_menu_button_selected = false;
    for command in commands {
        #[expect(
            clippy::wildcard_enum_match_arm,
            reason = "as the partial switch of the Odin code, the other commands do not leave the scene"
        )]
        match command {
            InputCommand::KeyChoose => choose_requested = true,
            InputCommand::SceneGameWonGoToMenuButtonSelected => go_to_menu_button_selected = true,
            _ => {}
        }
    }

    SceneGameWonResult::new(choose_requested || go_to_menu_button_selected)
}

#[cfg(test)]
#[path = "scene_game_won_integration_tests.rs"]
mod integration_tests;

#[cfg(test)]
#[path = "scene_game_won_scene_tests.rs"]
mod scene_tests;

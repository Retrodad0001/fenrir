//! The startup scene: the title and the menu that starts the game or quits it.

use std::collections::VecDeque;

use fenrir_utils::graphics::{Gpu, upload_to_instance_buffer};
use fenrir_utils::physics::TICKS_PER_SECOND;
use fenrir_utils::types::Camera2D;
use glam::{IVec2, Mat4};

use crate::core_debug::DebugInfo;
use crate::core_graphics::{
    Glyph, OldTvPipeline, PreviousTick, Renderer, SurfaceOfWindow, UiPipeline, UniformSlotKind,
    WavePipeline, read_layer_size_of_atlases,
};
use crate::core_input::InputCommand;
use crate::core_rendering::{
    begin_frame, begin_world_pass, calculate_progress_of_collapse, calculate_view_projection,
    determine_menu_choice_based_on_scene_startup_menu_choice, draw_centered_title,
    draw_collapsing_frame, draw_menu_items, draw_post_pass, draw_quads_of_list, draw_ui_pass,
    end_frame, push_shaders_of_pipeline, read_uniform_slot,
};
use crate::core_scenes::{CollapseKind, SceneKind, SceneRequestKind};
use crate::shaders::{ShaderOldTvVertex, ShaderSpriteVertex, ShaderWaveVertex};

/// The ticks the frame of the startup scene takes to collapse.
pub(crate) const SCENE_STARTUP_COLLAPSE_TICKS: i32 = TICKS_PER_SECOND / 2;

/// The state of the startup scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SceneStartupState {
    /// The marked menu item.
    pub(crate) menu_choice: SceneStartupMenuChoiceKind,
    /// The ticks the frame has collapsed.
    pub(crate) collapse_ticks: i32,
    /// How far the collapse of the frame is.
    pub(crate) collapse: CollapseKind,
    /// Whether the player asked to quit in the last tick.
    pub(crate) quit_requested: bool,
}

/// Creates the state of the startup scene with start game marked.
#[must_use]
#[expect(
    clippy::unnecessary_box_returns,
    reason = "the state of a scene lives on the heap, as the Odin procedure allocates it"
)]
pub(crate) fn create_scene_startup_state() -> Box<SceneStartupState> {
    Box::new(SceneStartupState {
        menu_choice: SceneStartupMenuChoiceKind::StartGame,
        ..SceneStartupState::default()
    })
}

/// The menu items of the startup scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SceneStartupMenuChoiceKind {
    /// Start a game.
    #[default]
    StartGame,
    /// Quit the game.
    QuitGame,
}

/// Every menu item of the startup scene, in the order of the enum.
pub(crate) const SCENE_STARTUP_MENU_CHOICE_KINDS: [SceneStartupMenuChoiceKind; 2] = [
    SceneStartupMenuChoiceKind::StartGame,
    SceneStartupMenuChoiceKind::QuitGame,
];

/// What the startup scene asks of the game after a tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SceneStartupResult {
    /// The request of the scene.
    pub(crate) request: SceneRequestKind,
}

impl SceneStartupResult {
    /// Creates the result of a tick of the startup scene.
    #[must_use]
    pub(crate) const fn new(request: SceneRequestKind) -> Self {
        Self { request }
    }
}

/// Returns the menu item that is marked after a command, and whether it is chosen.
#[must_use]
pub(crate) fn determine_scene_startup_menu_mark_based_on_commands(
    command: Option<InputCommand>,
    menu_choice_pointed: Option<SceneStartupMenuChoiceKind>,
    index_carried: usize,
    chosen_carried: bool,
    collapse: CollapseKind,
) -> (usize, bool) {
    if collapse == CollapseKind::Running || chosen_carried {
        return (index_carried, chosen_carried);
    }

    let item_count = SCENE_STARTUP_MENU_CHOICE_KINDS.len();
    let mut index_carried = index_carried;
    if command == Some(InputCommand::KeySelectUp) {
        index_carried = (index_carried + item_count - 1) % item_count;
    } else if command == Some(InputCommand::KeySelectDown) {
        index_carried = (index_carried + 1) % item_count;
    }

    if let Some(menu_choice) = menu_choice_pointed {
        index_carried = menu_choice as usize;
    }

    if command == Some(InputCommand::SceneStartupStartGameSelected) {
        index_carried = SceneStartupMenuChoiceKind::StartGame as usize;
    } else if command == Some(InputCommand::SceneStartupQuitGameSelected) {
        index_carried = SceneStartupMenuChoiceKind::QuitGame as usize;
    }

    let mark_of_the_menu = matches!(
        command,
        Some(
            InputCommand::KeyChoose
                | InputCommand::SceneStartupStartGameSelected
                | InputCommand::SceneStartupQuitGameSelected
        )
    );

    (index_carried, mark_of_the_menu)
}

/// Adds the title, the menu items and the collapsing frame of the startup scene to the lists of
/// the renderer.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn scene_startup_draw(
    renderer: &mut Renderer,
    menu_choice: SceneStartupMenuChoiceKind,
    collapse_ticks: i32,
    previous_tick: Option<PreviousTick>,
    alpha: f32,
    menu_texts: &[&'static str; 2],
    menu_title_y: f32,
    menu_item_spacing: f32,
    line_height: f32,
    projection_size: IVec2,
    glyphs_text: &[Glyph],
) {
    let layer_size = read_layer_size_of_atlases(renderer.atlases.as_ref());
    draw_centered_title(
        &mut renderer.ui.glyphs,
        renderer.ui.title_text,
        layer_size,
        renderer.ui.title_color,
        menu_title_y,
        line_height,
        projection_size,
        glyphs_text,
    );
    draw_menu_items(
        &mut renderer.ui.glyphs,
        &mut renderer.world.waves,
        layer_size,
        determine_menu_choice_based_on_scene_startup_menu_choice(menu_choice),
        menu_texts,
        renderer.world.menu_marked_color,
        renderer.ui.menu_unmarked_color,
        menu_title_y,
        menu_item_spacing,
        line_height,
        projection_size,
        glyphs_text,
    );

    let tick_previous = previous_tick.unwrap_or_default();
    draw_collapsing_frame(
        &mut renderer.post.frames,
        calculate_progress_of_collapse(
            collapse_ticks,
            tick_previous.collapse_ticks,
            previous_tick.is_some(),
            SCENE_STARTUP_COLLAPSE_TICKS,
            alpha,
        ),
        renderer.frame_size,
        renderer.post.width_collapse_start,
        projection_size,
    );
}

/// Draws the lists of the startup scene into the frame textures: the waving menu item, the text
/// and the old tv look.
pub(crate) fn scene_startup_render_frame(
    renderer: &mut Renderer,
    gpu_device: Option<&Gpu>,
    surface: Option<&SurfaceOfWindow>,
    projection: Mat4,
    camera: Camera2D,
    seconds: f32,
    debug_info: &mut DebugInfo,
) {
    let Some(gpu_device) = gpu_device else {
        return;
    };
    let Some(mut frame_targets) = begin_frame(
        gpu_device,
        surface,
        renderer.world.target.as_ref(),
        renderer.output_texture.as_ref(),
        renderer.frame_size,
    ) else {
        return;
    };

    let world_waves_uploaded = upload_to_instance_buffer(
        gpu_device,
        &mut renderer.world.waves_buffer,
        bytemuck::cast_slice(&renderer.world.waves),
    );
    let ui_glyphs_uploaded = upload_to_instance_buffer(
        gpu_device,
        &mut renderer.ui.glyphs_buffer,
        bytemuck::cast_slice(&renderer.ui.glyphs),
    );
    let post_frames_uploaded = upload_to_instance_buffer(
        gpu_device,
        &mut renderer.post.frames_buffer,
        bytemuck::cast_slice(&renderer.post.frames),
    );

    let view_projection = calculate_view_projection(camera, projection);

    renderer.world.wave_pipeline = WavePipeline {
        vertex_shader: ShaderWaveVertex::new(view_projection, seconds),
    };
    if let (Some(world_target), Some(bindings)) = (&renderer.world.target, &renderer.bindings) {
        let mut world_pass = begin_world_pass(
            &mut frame_targets.command_buffer,
            world_target,
            renderer.world.frame_clear_color,
        );
        let uniform_slot = read_uniform_slot(bindings, UniformSlotKind::Waves);
        push_shaders_of_pipeline(
            &gpu_device.queue,
            uniform_slot,
            bytemuck::bytes_of(&renderer.world.wave_pipeline.vertex_shader),
        );

        if let Some(atlas_binding) = &bindings.atlas_bind_group
            && world_waves_uploaded
            && !renderer.world.waves.is_empty()
        {
            draw_quads_of_list(
                &mut world_pass,
                renderer.quad_geometry.as_ref(),
                renderer.world.wave_render_pipeline.as_ref(),
                atlas_binding,
                uniform_slot,
                renderer.world.waves_buffer.buffer.as_ref(),
                renderer.world.waves.len(),
            );
        }
    }

    renderer.ui.pipeline = UiPipeline {
        vertex_shader: ShaderSpriteVertex::new(view_projection),
    };
    draw_ui_pass(
        &mut frame_targets.command_buffer,
        renderer,
        ui_glyphs_uploaded,
        gpu_device,
    );

    renderer.post.pipeline = OldTvPipeline {
        vertex_shader: ShaderOldTvVertex::new(
            calculate_view_projection(Camera2D::new(IVec2::new(0, 0), 1.0), projection),
            seconds,
        ),
    };
    draw_post_pass(
        &mut frame_targets,
        &renderer.post,
        renderer.quad_geometry.as_ref(),
        renderer.world.target.as_ref(),
        renderer.sampler.as_ref(),
        post_frames_uploaded,
        gpu_device,
        renderer.bindings.as_ref(),
    );
    end_frame(frame_targets, gpu_device, surface, debug_info);
}

/// Runs a tick of the startup scene: marks and chooses menu items and collapses the frame after
/// start game is chosen.
#[must_use]
pub(crate) fn scene_startup_update(
    scene_state: &mut SceneStartupState,
    commands: &VecDeque<InputCommand>,
) -> SceneStartupResult {
    let mut menu_choice_pointed = None;
    for command in commands {
        if *command == InputCommand::SceneStartupStartGamePointed {
            menu_choice_pointed = Some(SceneStartupMenuChoiceKind::StartGame);
        } else if *command == InputCommand::SceneStartupQuitGamePointed {
            menu_choice_pointed = Some(SceneStartupMenuChoiceKind::QuitGame);
        }
    }

    let (mut index_of_the_marked_choice, mut chosen) =
        determine_scene_startup_menu_mark_based_on_commands(
            None,
            menu_choice_pointed,
            scene_state.menu_choice as usize,
            false,
            scene_state.collapse,
        );

    scene_state.quit_requested = false;
    for command in commands {
        if scene_state.quit_requested {
            break;
        }

        if *command == InputCommand::QuitRequested {
            scene_state.quit_requested = true;
        } else if matches!(
            command,
            InputCommand::KeySelectUp
                | InputCommand::KeySelectDown
                | InputCommand::KeyChoose
                | InputCommand::SceneStartupStartGameSelected
                | InputCommand::SceneStartupQuitGameSelected
        ) {
            (index_of_the_marked_choice, chosen) =
                determine_scene_startup_menu_mark_based_on_commands(
                    Some(*command),
                    menu_choice_pointed,
                    index_of_the_marked_choice,
                    chosen,
                    scene_state.collapse,
                );
        }
    }

    if scene_state.quit_requested {
        if scene_state.collapse == CollapseKind::Ended {
            scene_state.collapse = CollapseKind::None;
        }

        return SceneStartupResult::new(SceneRequestKind::Quit);
    }

    let start_chosen =
        chosen && index_of_the_marked_choice == SceneStartupMenuChoiceKind::StartGame as usize;
    let quit_chosen =
        chosen && index_of_the_marked_choice == SceneStartupMenuChoiceKind::QuitGame as usize;

    scene_state.menu_choice = SCENE_STARTUP_MENU_CHOICE_KINDS
        .get(index_of_the_marked_choice)
        .copied()
        .unwrap_or_default();

    if scene_state.collapse == CollapseKind::Running {
        let collapse_ticks = scene_state.collapse_ticks + 1;
        if collapse_ticks >= SCENE_STARTUP_COLLAPSE_TICKS {
            (scene_state.collapse_ticks, scene_state.collapse) =
                (SCENE_STARTUP_COLLAPSE_TICKS, CollapseKind::Ended);
        } else {
            (scene_state.collapse_ticks, scene_state.collapse) =
                (collapse_ticks, CollapseKind::Running);
        }
    } else if start_chosen {
        (scene_state.collapse_ticks, scene_state.collapse) = (0, CollapseKind::Running);
    } else {
        (scene_state.collapse_ticks, scene_state.collapse) = (0, CollapseKind::None);
    }

    let request = if scene_state.collapse == CollapseKind::Ended {
        SceneRequestKind::NewGame
    } else if quit_chosen {
        SceneRequestKind::Quit
    } else {
        SceneRequestKind::None
    };

    SceneStartupResult::new(request)
}

/// Switches the scene to a new startup scene.
pub(crate) fn switch_world_to_scene_startup(scene_kind: &mut Option<SceneKind>) {
    *scene_kind = Some(SceneKind::Startup(create_scene_startup_state()));
}

#[cfg(test)]
#[path = "scene_startup_integration_tests.rs"]
mod integration_tests;

#[cfg(test)]
#[path = "scene_startup_scene_tests.rs"]
mod scene_tests;

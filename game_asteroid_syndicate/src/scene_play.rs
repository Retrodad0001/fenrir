//! The play scene: a small asteroid in the middle of the field, drawn with the analog tv look.

use std::collections::VecDeque;

use fenrir_utils::graphics::{Gpu, NO_TINT_COLOR, SpriteInstance, upload_to_instance_buffer};
use fenrir_utils::math::{METER, convert_irect_to_frect};
use fenrir_utils::types::{Camera2D, FColor, FRect, IRect};
use glam::{IVec2, Mat4, Vec2};

use crate::core_entities::AsteroidSmall;
use crate::core_game_settings::GameSettings;
use crate::core_graphics::{
    AnalogPipeline, Renderer, SpritePipeline, SurfaceOfWindow, UniformSlotKind,
};
use crate::core_input::InputCommand;
use crate::core_rendering::{
    PIXELS_PER_METER, begin_frame, begin_pass_on_target, calculate_screen_rect,
    calculate_view_projection, draw_analog_pass, draw_atlas_sprite_when_visible,
    draw_quads_of_list, end_frame, read_uniform_slot,
};
use crate::shaders::{ShaderAnalogFragment, ShaderSpriteVertex};

/// The state of the play scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ScenePlayState {
    /// The world of the play scene.
    pub(crate) world_state: ScenePlaySimulationState,
}

/// Creates the state of the play scene with the small asteroid in the middle of the field.
#[must_use]
#[expect(
    clippy::unnecessary_box_returns,
    reason = "the state of a scene lives on the heap, as the Odin procedure allocates it"
)]
pub(crate) fn create_scene_play_state(game_settings: GameSettings) -> Box<ScenePlayState> {
    Box::new(ScenePlayState {
        world_state: ScenePlaySimulationState::new(AsteroidSmall::new(IRect::new(
            (game_settings.field_width - game_settings.asteroid_small_width) / 2,
            (game_settings.field_height - game_settings.asteroid_small_height) / 2,
            game_settings.asteroid_small_width,
            game_settings.asteroid_small_height,
        ))),
    })
}

/// The world of the play scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ScenePlaySimulationState {
    /// The small asteroid.
    pub(crate) asteroid_small: AsteroidSmall,
}

impl ScenePlaySimulationState {
    /// Creates the world of the play scene.
    #[must_use]
    pub(crate) const fn new(asteroid_small: AsteroidSmall) -> Self {
        Self { asteroid_small }
    }
}

/// What the play scene asks of the game after a tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ScenePlayResult {
    /// Whether the player asked for the main menu.
    pub(crate) main_menu_requested: bool,
    /// Whether the play scene is paused after the tick.
    pub(crate) paused: bool,
}

impl ScenePlayResult {
    /// Creates the result of a tick of the play scene.
    #[must_use]
    pub(crate) const fn new(main_menu_requested: bool, paused: bool) -> Self {
        Self {
            main_menu_requested,
            paused,
        }
    }
}

/// Adds the small asteroid to the sprites of the frame when it lies on the screen.
pub(crate) fn scene_play_draw(
    instances: &mut Vec<SpriteInstance>,
    layer_size: IVec2,
    collider_of_the_asteroid_small: IRect,
    source_of_the_asteroid_small: FRect,
    camera: Camera2D,
    projection_size: IVec2,
) {
    let draw_rect =
        convert_irect_to_frect(collider_of_the_asteroid_small, METER / PIXELS_PER_METER);
    draw_atlas_sprite_when_visible(
        instances,
        source_of_the_asteroid_small,
        Vec2::new(draw_rect.x, draw_rect.y),
        NO_TINT_COLOR,
        calculate_screen_rect(camera, projection_size),
        layer_size,
    );
}

/// Draws the sprites of the play scene into the frame texture, which it clears first, draws the
/// frame texture with the analog tv look into the final frame texture, and shows the frame.
pub(crate) fn scene_play_render_frame(
    renderer: &mut Renderer,
    gpu_device: Option<&Gpu>,
    surface: Option<&SurfaceOfWindow>,
    frame_clear_color: FColor,
    projection: Mat4,
    camera: Camera2D,
    seconds: f32,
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

    let world_sprites_uploaded = upload_to_instance_buffer(
        gpu_device,
        &mut renderer.world.sprites_buffer,
        bytemuck::cast_slice(&renderer.world.sprites),
    );

    renderer.world.pipeline = SpritePipeline {
        vertex_shader: ShaderSpriteVertex::new(calculate_view_projection(camera, projection)),
    };
    if let (Some(world_target), Some(bindings)) = (&renderer.world.target, &renderer.bindings) {
        let world_target_view = world_target.create_view(&wgpu::TextureViewDescriptor::default());
        let uniform_slot = read_uniform_slot(bindings, UniformSlotKind::World);
        let mut world_pass = begin_pass_on_target(
            &mut frame_targets.command_buffer,
            &world_target_view,
            frame_clear_color,
            renderer.world.pipeline,
            &gpu_device.queue,
            uniform_slot,
        );
        if let Some(atlas_binding) = &bindings.atlas_bind_group
            && world_sprites_uploaded
            && !renderer.world.sprites.is_empty()
        {
            draw_quads_of_list(
                &mut world_pass,
                atlas_binding,
                renderer.quad_geometry.as_ref(),
                renderer.world.render_pipeline.as_ref(),
                uniform_slot,
                renderer.world.sprites_buffer.buffer.as_ref(),
                renderer.world.sprites.len(),
            );
        }
    }

    renderer.analog.pipeline = AnalogPipeline {
        fragment_shader: ShaderAnalogFragment::new(renderer.analog.analog_effect, seconds),
    };
    draw_analog_pass(
        &mut frame_targets,
        &renderer.analog,
        renderer.world.target.as_ref(),
        renderer.sampler.as_ref(),
        gpu_device,
        renderer.bindings.as_ref(),
    );

    end_frame(frame_targets, gpu_device, surface);
}

/// Runs a tick of the play scene: asks for the main menu on the back key and pauses or goes on
/// on the pause key.
#[must_use]
pub(crate) fn scene_play_update(
    commands: &VecDeque<InputCommand>,
    paused: bool,
) -> ScenePlayResult {
    let mut main_menu_requested = false;
    let mut paused_after_the_tick = paused;
    for command in commands {
        match command {
            InputCommand::KeyBack => main_menu_requested = true,
            InputCommand::RequestPauseOnOff => paused_after_the_tick = !paused_after_the_tick,
            InputCommand::KeyChoose
            | InputCommand::SceneMainMenuStartPointed
            | InputCommand::SceneMainMenuStartSelected
            | InputCommand::RequestCloseWindow
            | InputCommand::WindowResized => {}
        }
    }

    ScenePlayResult::new(main_menu_requested, paused_after_the_tick)
}

#[cfg(test)]
#[path = "scene_play_integration_tests.rs"]
mod integration_tests;

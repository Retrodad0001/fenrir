//! The game scene: thousands of lights and torches bounce through a cave whose inner walls move
//! up and down and cast the shadows of the lights.

use std::collections::VecDeque;

use fenrir_utils::ai::get_cell_index;
use fenrir_utils::graphics::{
    Gpu, NO_TINT_COLOR, QuadGeometry, SpriteInstance, upload_to_instance_buffer,
};
use fenrir_utils::math::{
    calculate_center_frect, calculate_distance_per_tick, calculate_screen_rect_in_world,
    convert_irect_to_frect,
};
use fenrir_utils::physics::{check_collision_frecs, check_collision_recs, get_collision_rec};
use fenrir_utils::random::{DefaultRandomState, get_random_i32_between};
use fenrir_utils::types::{Camera2D, FColor, FRect, IRect};
use glam::{IVec2, Mat4, Vec2};

use crate::atlas_generated::AtlasSpriteKind;
use crate::atlas_sprites_generated::frame_of_sprite;
use crate::core_entities::{Light, Wall, WallDirectionKind};
use crate::core_game_settings::{GameSettings, convert_meters_to_world_units as meters};
use crate::core_graphics::{
    BindingsOfRenderer, CompositePass, CompositePipeline, GpuFrame, LightOfPreviousTick,
    LightPipeline, OverlayPipeline, Renderer, SurfaceOfWindow, UniformSlot, UniformSlotKind,
    upload_regions_of_wall_picture, upload_wall_picture_anew,
};
use crate::core_input::InputCommand;
use crate::core_rendering::{
    ALL_AROUND_BEAM_COSINE, ATLAS_INDEX, PIXELS_PER_METER, UNIT_OF_A_PIXEL, acquire_gpu_frame,
    calculate_color_of_light, calculate_reaches_of_lights, calculate_view_projection,
    convert_fcolor_to_wgpu_color, copy_output_to_swapchain_and_submit, create_buffer_bind_group,
    create_frame_and_light_bind_group, draw_instances_of_list, draw_texture_pro, draw_texture_rec,
    push_shaders_of_pipeline, read_uniform_slot, run_overlay_pass, upload_lists_of_overlay_pass,
};
use crate::shaders::{
    ShaderLightFragment, ShaderLightVertex, ShaderLightingFragment, ShaderLightingVertex,
    ShaderShadowMapCompute, ShaderSpriteFragment, ShaderSpriteVertex,
};
use fenrir_utils::math::METER;

/// The height of the cave.
pub(crate) const CAVE_HEIGHT: i32 = meters(43.2);
/// The height of the cave in pixels.
pub(crate) const CAVE_HEIGHT_IN_PIXELS: i32 = CAVE_HEIGHT * PIXELS_PER_METER / METER;
/// The width of the cave.
pub(crate) const CAVE_WIDTH: i32 = meters(76.8);
/// The width of the cave in pixels.
pub(crate) const CAVE_WIDTH_IN_PIXELS: i32 = CAVE_WIDTH * PIXELS_PER_METER / METER;
/// How many walls stand at the edges of the cave.
pub(crate) const EDGE_WALL_MAX: usize = 4;
/// The width and the height of a cell of the grid.
pub(crate) const GRID_CELL_SIZE: i32 = meters(1.6);
/// How many columns the grid has.
pub(crate) const GRID_COLUMN_MAX: i32 = CAVE_WIDTH / GRID_CELL_SIZE;
/// How many rows the grid has.
pub(crate) const GRID_ROW_MAX: i32 = CAVE_HEIGHT / GRID_CELL_SIZE;
/// How many walls stand inside the cave.
pub(crate) const INNER_WALL_MAX: usize = 85;
/// How many lights a place of a new world holds at most.
pub(crate) const LIGHTS_PER_PLACE_MAX: usize = 4;
/// How many lights the cave holds.
pub(crate) const LIGHT_MAX: usize = 4000;
/// How many walls the cave holds.
pub(crate) const WALL_MAX: usize = EDGE_WALL_MAX + INNER_WALL_MAX;

/// The state of the game scene.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SceneGameState {
    /// The world of the lights and the walls.
    pub(crate) world_state: SceneGameSimulationState,
}

/// The world of the lights and the walls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SceneGameSimulationState {
    /// The walls of the cave.
    pub(crate) walls: [Wall; WALL_MAX],
    /// How many walls the cave holds.
    pub(crate) wall_count: usize,
    /// The lights of the cave, one place per light.
    pub(crate) lights: Vec<Light>,
    /// How many lights the cave holds.
    pub(crate) light_count: usize,
    /// The grid that finds the lights that may collide.
    pub(crate) grid: Grid,
    /// The collisions of the tick.
    pub(crate) collisions: Collisions,
}

impl Default for SceneGameSimulationState {
    fn default() -> Self {
        Self {
            walls: [Wall::default(); WALL_MAX],
            wall_count: 0,
            lights: vec![Light::default(); LIGHT_MAX],
            light_count: 0,
            grid: Grid::default(),
            collisions: Collisions::default(),
        }
    }
}

/// The look of the game scene.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct SceneGameLook {
    /// The tint of the walls.
    pub(crate) wall_color: FColor,
    /// How strong a light shines, between 0 and 1.
    pub(crate) light_strength: f32,
    /// Half the angle of the beam of a torch in radians.
    pub(crate) torch_beam_half_angle: f32,
    /// How far the hue turns from one light to the next.
    pub(crate) light_hue_turn: f32,
    /// The saturation of the lights, between 0 and 1.
    pub(crate) light_saturation: f32,
    /// The lightness of the lights, between 0 and 1.
    pub(crate) light_lightness: f32,
}

impl SceneGameLook {
    /// Creates the look of the game scene.
    ///
    /// # Panics
    ///
    /// Panics when the light strength, saturation or lightness is not between 0 and 1, or the half
    /// angle of the torch beam is negative.
    #[must_use]
    pub(crate) fn new(
        wall_color: FColor,
        light_strength: f32,
        torch_beam_half_angle: f32,
        light_hue_turn: f32,
        light_saturation: f32,
        light_lightness: f32,
    ) -> Self {
        assert!(
            (0.0..=1.0).contains(&light_strength)
                && (0.0..=1.0).contains(&light_saturation)
                && (0.0..=1.0).contains(&light_lightness),
            "the light strength {light_strength}, saturation {light_saturation} and lightness {light_lightness} of the game look are not all between 0 and 1"
        );

        assert!(
            torch_beam_half_angle >= 0.0,
            "the half angle of a torch beam is {torch_beam_half_angle}, which is negative"
        );

        Self {
            wall_color,
            light_strength,
            torch_beam_half_angle,
            light_hue_turn,
            light_saturation,
            light_lightness,
        }
    }
}

/// What a tick of the game scene asks of the demo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SceneGameOutcome {
    /// Whether the demo is paused.
    pub(crate) paused: bool,
}

impl SceneGameOutcome {
    /// Creates the outcome of a tick of the game scene.
    #[must_use]
    pub(crate) const fn new(paused: bool) -> Self {
        Self { paused }
    }
}

/// The grid that finds the lights that may collide: the lights of every cell, cell after cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Grid {
    /// The cells of the grid, row after row.
    pub(crate) cells: Vec<GridCell>,
    /// The ids of the lights of the cells.
    pub(crate) entries: Vec<usize>,
}

impl Default for Grid {
    fn default() -> Self {
        const GRID_CELL_MAX: usize = (GRID_COLUMN_MAX * GRID_ROW_MAX) as usize;
        const GRID_CELLS_PER_LIGHT_MAX: usize = 4;
        const GRID_ENTRY_MAX: usize = LIGHT_MAX * GRID_CELLS_PER_LIGHT_MAX;
        Self {
            cells: vec![GridCell::default(); GRID_CELL_MAX],
            entries: vec![0; GRID_ENTRY_MAX],
        }
    }
}

/// A cell of the grid: where its entries start among the entries of the grid, and how many it
/// holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct GridCell {
    /// Where the entries of the cell start.
    pub(crate) start: usize,
    /// How many entries the cell holds.
    pub(crate) fill: usize,
}

/// A place of a new world and the lights that cover it, to find free places for new lights.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PlaceOfLights {
    /// The ids of the lights that cover the place.
    pub(crate) light_ids: [usize; LIGHTS_PER_PLACE_MAX],
    /// How many lights cover the place.
    pub(crate) light_count: usize,
}

/// The collisions of a tick.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Collisions {
    /// The collisions in the order they were found.
    pub(crate) events: Vec<CollisionEvent>,
}

/// A collision of a light with another light or a wall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CollisionEvent {
    /// What the light collides with.
    pub(crate) collision_kind: CollisionKind,
    /// The id of the light.
    pub(crate) light_id: usize,
    /// The id of the other light or of the wall.
    pub(crate) other_id: usize,
    /// The axis on which the overlap is the smallest.
    pub(crate) axis_kind: AxisKind,
    /// How far the two overlap on that axis.
    pub(crate) overlap: i32,
}

impl CollisionEvent {
    /// Creates a collision.
    ///
    /// # Panics
    ///
    /// Panics when the overlap is negative.
    #[must_use]
    pub(crate) fn new(
        collision_kind: CollisionKind,
        light_id: usize,
        other_id: usize,
        axis_kind: AxisKind,
        overlap: i32,
    ) -> Self {
        assert!(
            overlap >= 0,
            "the light id {light_id}, other id {other_id} and overlap {overlap} of a collision event are not all 0 or more"
        );

        Self {
            collision_kind,
            light_id,
            other_id,
            axis_kind,
            overlap,
        }
    }
}

/// What a light collides with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CollisionKind {
    /// Another light.
    TwoLights,
    /// A wall.
    LightAndWall,
}

/// An axis of the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AxisKind {
    /// The horizontal axis.
    X,
    /// The vertical axis.
    Y,
}

/// Returns the cell of a coordinate, held inside the grid.
#[must_use]
pub(crate) fn calculate_cell_of_coordinate(coordinate: i32, cell_size: i32, cell_max: i32) -> i32 {
    (coordinate / cell_size).max(0).min(cell_max - 1)
}

/// Returns the first and the last cell a collider covers.
#[must_use]
pub(crate) fn calculate_cells_of_collider(
    irect: IRect,
    cell_size: i32,
    grid_size: IVec2,
) -> (IVec2, IVec2) {
    let first_cell = IVec2::new(
        calculate_cell_of_coordinate(irect.x, cell_size, grid_size.x),
        calculate_cell_of_coordinate(irect.y, cell_size, grid_size.y),
    );
    let last_cell = IVec2::new(
        calculate_cell_of_coordinate(irect.x + irect.w, cell_size, grid_size.x),
        calculate_cell_of_coordinate(irect.y + irect.h, cell_size, grid_size.y),
    );

    (first_cell, last_cell)
}

/// Returns twice the center of a rectangle on an axis.
#[must_use]
pub(crate) const fn calculate_center_twice_of_irect_on_axis(
    irect: IRect,
    axis_kind: AxisKind,
) -> i32 {
    let corner = IVec2::new(irect.x, irect.y);
    let size = IVec2::new(irect.w, irect.h);

    2 * read_component_of_axis(corner, axis_kind) + read_component_of_axis(size, axis_kind)
}

/// Returns where a collider is drawn between the place of the last tick and this one, or `None`
/// when the last tick did not hold it or it jumped farther than the distance.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "the moves of a tick are far below the size where f32 loses whole units"
)]
pub(crate) fn calculate_collider_between_ticks(
    collider: IRect,
    place_before: Option<IVec2>,
    distance_max: i32,
    alpha: f32,
) -> Option<IRect> {
    let place_before = place_before?;
    let distance = IVec2::new(collider.x - place_before.x, collider.y - place_before.y);
    if distance.x.abs() > distance_max || distance.y.abs() > distance_max {
        return None;
    }

    Some(IRect::new(
        place_before.x + (distance.x as f32 * alpha).round() as i32,
        place_before.y + (distance.y as f32 * alpha).round() as i32,
        collider.w,
        collider.h,
    ))
}

/// Returns a collider moved by a distance.
#[must_use]
pub(crate) const fn calculate_collider_moved_by_distance(irect: IRect, distance: IVec2) -> IRect {
    let mut irect = irect;
    irect.x += distance.x;
    irect.y += distance.y;

    irect
}

/// Returns the highest and the lowest place the inner walls reach: the edge walls at the top and
/// at the bottom of the cave.
#[must_use]
pub(crate) const fn calculate_top_and_bottom_limit_of_walls(edge_thickness: i32) -> (i32, i32) {
    let top_and_the_bottom_limit_of_the_walls = edge_thickness;
    let top_and_the_bottom_limit_of_the_walls_2 = CAVE_HEIGHT - edge_thickness;

    (
        top_and_the_bottom_limit_of_the_walls,
        top_and_the_bottom_limit_of_the_walls_2,
    )
}

/// Returns a collider of a size at a random place inside the edges of the cave that no wall and
/// no light covers, or `None` when no free place was found in the tries. Without places of
/// lights, only the walls are checked.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn create_a_collider_at_a_free_place(
    generator: &mut DefaultRandomState,
    size: IVec2,
    walls: &[IRect],
    light_colliders: &[IRect],
    places: &[PlaceOfLights],
    place_size: IVec2,
    cell_size: i32,
    placement_tries: usize,
    edge_thickness: i32,
) -> Option<IRect> {
    for _ in 0..placement_tries {
        const PLACEMENT_STEP: i32 = meters(0.01);
        let random_number_between_x = get_random_i32_between(
            edge_thickness / PLACEMENT_STEP + 1,
            (CAVE_WIDTH - edge_thickness - size.x) / PLACEMENT_STEP - 1,
            generator,
        );
        let random_number_between_y = get_random_i32_between(
            edge_thickness / PLACEMENT_STEP + 1,
            (CAVE_HEIGHT - edge_thickness - size.y) / PLACEMENT_STEP - 1,
            generator,
        );

        let result = IRect::new(
            random_number_between_x * PLACEMENT_STEP,
            random_number_between_y * PLACEMENT_STEP,
            size.x,
            size.y,
        );
        let on_a_wall = walls.iter().any(|wall| check_collision_recs(*wall, result));
        if on_a_wall {
            continue;
        }

        if places.is_empty() {
            return Some(result);
        }

        let (first_cell, last_cell) = calculate_cells_of_collider(result, cell_size, place_size);
        let mut free = true;
        for row in first_cell.y..=last_cell.y {
            for column in first_cell.x..=last_cell.x {
                let Some(index_of_the_cell) = get_cell_index(IVec2::new(column, row), place_size)
                else {
                    continue;
                };

                let Some(place) = places.get(index_of_the_cell) else {
                    continue;
                };

                for other_id in place.light_ids.iter().take(place.light_count) {
                    if light_colliders
                        .get(*other_id)
                        .is_some_and(|light_collider| check_collision_recs(*light_collider, result))
                    {
                        free = false;
                    }
                }
            }
        }

        if !free {
            continue;
        }

        return Some(result);
    }

    None
}

/// Walks the rays of the lights of a list through the wall picture and writes how far they reach
/// into the rows of the lights in the distance buffer.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the wall picture, the sampler and the bind group layout wgpu needs"
)]
pub(crate) fn dispatch_shadows_of_lights(
    shadow_pass: &mut wgpu::ComputePass<'_>,
    gpu_device: &Gpu,
    buffer: &wgpu::Buffer,
    light_count: u32,
    first_row: u32,
    beam_cosine: f32,
    shadow_direction_count: u32,
    shadow_thread_count: u32,
    shadow_step: f32,
    wall_picture: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
    bindings: &BindingsOfRenderer,
    uniform_slot: Option<&UniformSlot>,
) {
    let Some(uniform_slot) = uniform_slot else {
        return;
    };

    let light_buffer = gpu_device
        .device
        .create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("many_lights_demo wall picture and lights"),
            layout: &bindings.shadow_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(wall_picture),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: buffer.as_entire_binding(),
                },
            ],
        });
    shadow_pass.set_bind_group(0, &light_buffer, &[]);
    let direction_count = shadow_direction_count;
    let thread_count = shadow_thread_count;
    let compute_shader = ShaderShadowMapCompute::new(
        light_count,
        direction_count,
        shadow_step,
        first_row,
        beam_cosine,
    );
    gpu_device
        .queue
        .write_buffer(&uniform_slot.buffer, 0, bytemuck::bytes_of(&compute_shader));
    shadow_pass.set_bind_group(2, &uniform_slot.bind_group, &[]);

    let invocation_count = light_count * direction_count;
    shadow_pass.dispatch_workgroups(invocation_count.div_ceil(thread_count), 1, 1);
}

/// Draws the lights of a list into the light texture with the uniform data of the light pipeline.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the GPU and the uniform slots wgpu needs"
)]
pub(crate) fn draw_lights_of_list(
    light_pass: &mut wgpu::RenderPass<'_>,
    gpu_device: &Gpu,
    quad_geometry: &QuadGeometry,
    instance_buffer: Option<&wgpu::Buffer>,
    light_count: usize,
    pipeline: LightPipeline,
    vertex_uniform_slot: Option<&UniformSlot>,
    fragment_uniform_slot: Option<&UniformSlot>,
) {
    let (Some(vertex_uniform_slot), Some(fragment_uniform_slot)) =
        (vertex_uniform_slot, fragment_uniform_slot)
    else {
        return;
    };

    push_shaders_of_pipeline(
        &gpu_device.queue,
        Some(vertex_uniform_slot),
        bytemuck::bytes_of(&pipeline.vertex_shader),
        Some(fragment_uniform_slot),
        bytemuck::bytes_of(&pipeline.fragment_shader),
    );
    light_pass.set_bind_group(0, &vertex_uniform_slot.bind_group, &[]);
    light_pass.set_bind_group(2, &fragment_uniform_slot.bind_group, &[]);
    draw_instances_of_list(light_pass, quad_geometry, instance_buffer, light_count);
}

/// Records a collision on the axis where the two overlap the least.
#[expect(
    clippy::useless_let_if_seq,
    reason = "the axis is found as the Odin procedure finds it"
)]
pub(crate) fn record_collision_of_lights(
    events: &mut Vec<CollisionEvent>,
    collision_kind: CollisionKind,
    light_id: usize,
    other_id: usize,
    overlap_width: i32,
    overlap_height: i32,
) {
    let mut axis_kind = AxisKind::X;
    let mut overlap = overlap_width;
    if overlap_width > overlap_height {
        axis_kind = AxisKind::Y;
        overlap = overlap_height;
    }

    events.push(CollisionEvent::new(
        collision_kind,
        light_id,
        other_id,
        axis_kind,
        overlap,
    ));
}

/// Adds the lights the camera shows to the glows and the torches, the walls and the lights to the
/// sprites of the overlay, and the frame texture to the frames of the composite pass.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
#[expect(
    clippy::too_many_lines,
    reason = "the scene is drawn in one place, as the Odin procedure does"
)]
#[expect(
    clippy::cast_precision_loss,
    reason = "the reaches and the velocities of the lights are far below the size where f32 loses whole units"
)]
#[expect(
    clippy::useless_let_if_seq,
    reason = "the turns of the sprites are found as the Odin procedure finds them"
)]
pub(crate) fn scene_game_draw(
    light_glows: &mut Vec<SpriteInstance>,
    light_torches: &mut Vec<SpriteInstance>,
    torch_beam_cosine: &mut f32,
    composite_frames: &mut Vec<SpriteInstance>,
    composite_pipeline: &mut CompositePipeline,
    ambient_light: f32,
    overlay_sprites: &mut Vec<SpriteInstance>,
    layer_size: IVec2,
    lights: &[Light],
    lights_of_the_previous_tick: &[LightOfPreviousTick],
    light_distance_max: i32,
    alpha: f32,
    wall_colliders: &[IRect],
    look: SceneGameLook,
    camera: Camera2D,
    projection_size: IVec2,
) {
    let Some(view_in_pixels) = calculate_screen_rect_in_world(camera, projection_size) else {
        return;
    };
    let view = convert_irect_to_frect(view_in_pixels, 1);

    *torch_beam_cosine = look.torch_beam_half_angle.cos();
    *composite_pipeline = CompositePipeline {
        vertex_shader: ShaderLightingVertex {},
        fragment_shader: ShaderLightingFragment::new(ambient_light),
    };

    let source_of_the_ball = frame_of_sprite(AtlasSpriteKind::Ball0);
    for (light_id, light) in lights.iter().enumerate() {
        let light_before = lights_of_the_previous_tick.get(light_id);
        let light_collider_between_ticks = calculate_collider_between_ticks(
            light.collider,
            light_before.map(|light_before| light_before.place),
            light_distance_max,
            alpha,
        );
        let light_blended = light_collider_between_ticks.is_some();
        let light_collider = light_collider_between_ticks.unwrap_or(light.collider);
        let light_reach = light.reach as f32;
        let center_of_the_light =
            calculate_center_frect(convert_irect_to_frect(light_collider, UNIT_OF_A_PIXEL));
        let place_of_the_glow = FRect::new(
            center_of_the_light.x - light_reach,
            center_of_the_light.y - light_reach,
            2.0 * light_reach,
            2.0 * light_reach,
        );
        if !check_collision_frecs(place_of_the_glow, view) {
            continue;
        }

        let mut rotation: f32 = 0.0;
        let the_light_a_torch = light_id % 2 == 1;
        let instances = if the_light_a_torch {
            let velocity = light.velocity;
            let mut angle = calculate_atan2_as_odin(velocity.y as f32, velocity.x as f32);
            if light_blended {
                let velocity_before =
                    light_before.map_or(IVec2::ZERO, |light_before| light_before.velocity);
                angle = lerp_angle(
                    calculate_atan2_as_odin(velocity_before.y as f32, velocity_before.x as f32),
                    angle,
                    alpha,
                );
            }

            rotation = angle.to_degrees();
            &mut *light_torches
        } else {
            &mut *light_glows
        };

        let color = calculate_color_of_light(
            light_id,
            look.light_hue_turn,
            look.light_saturation,
            look.light_lightness,
        );
        draw_texture_pro(
            instances,
            ATLAS_INDEX,
            layer_size,
            source_of_the_ball,
            FRect::new(
                center_of_the_light.x,
                center_of_the_light.y,
                2.0 * light_reach,
                2.0 * light_reach,
            ),
            Vec2::new(light_reach, light_reach),
            rotation,
            FColor::new(color.r, color.g, color.b, look.light_strength),
        );
    }

    let source_of_the_paddle = frame_of_sprite(AtlasSpriteKind::Paddle0);
    for wall_collider in wall_colliders {
        let place_of_the_wall = convert_irect_to_frect(*wall_collider, UNIT_OF_A_PIXEL);
        if !check_collision_frecs(place_of_the_wall, view) {
            continue;
        }

        let center_of_the_wall = calculate_center_frect(place_of_the_wall);
        let mut size_of_the_sprite = Vec2::new(place_of_the_wall.w, place_of_the_wall.h);
        let mut rotation: f32 = 0.0;
        if place_of_the_wall.w > place_of_the_wall.h {
            size_of_the_sprite = Vec2::new(place_of_the_wall.h, place_of_the_wall.w);
            rotation = 90.0;
        }

        draw_texture_pro(
            overlay_sprites,
            ATLAS_INDEX,
            layer_size,
            source_of_the_paddle,
            FRect::new(
                center_of_the_wall.x,
                center_of_the_wall.y,
                size_of_the_sprite.x,
                size_of_the_sprite.y,
            ),
            size_of_the_sprite * 0.5,
            rotation,
            look.wall_color,
        );
    }

    for (light_id, light) in lights.iter().enumerate() {
        let place_of_the_light = convert_irect_to_frect(
            calculate_collider_between_ticks(
                light.collider,
                lights_of_the_previous_tick
                    .get(light_id)
                    .map(|light_before| light_before.place),
                light_distance_max,
                alpha,
            )
            .unwrap_or(light.collider),
            UNIT_OF_A_PIXEL,
        );
        if !check_collision_frecs(place_of_the_light, view) {
            continue;
        }

        draw_texture_rec(
            overlay_sprites,
            ATLAS_INDEX,
            layer_size,
            source_of_the_ball,
            Vec2::new(place_of_the_light.x, place_of_the_light.y),
            calculate_color_of_light(
                light_id,
                look.light_hue_turn,
                look.light_saturation,
                look.light_lightness,
            ),
        );
    }

    const SIZE_OF_THE_SCREEN_IN_THE_COMPOSITE_PASS: IVec2 = IVec2::new(1, 1);
    let size_of_the_screen = SIZE_OF_THE_SCREEN_IN_THE_COMPOSITE_PASS.as_vec2();
    draw_texture_rec(
        composite_frames,
        0,
        SIZE_OF_THE_SCREEN_IN_THE_COMPOSITE_PASS,
        FRect::new(0.0, 0.0, size_of_the_screen.x, size_of_the_screen.y),
        Vec2::new(0.0, 0.0),
        NO_TINT_COLOR,
    );
}

/// Casts the shadows of the lights, adds their light into the light texture, lights the floor
/// with it into the final frame texture, draws the overlay over it and shows the frame.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the surface of the window"
)]
#[expect(
    clippy::too_many_lines,
    reason = "the frame is drawn in one place, as the Odin procedure does"
)]
pub(crate) fn scene_game_render_frame(
    renderer: &mut Renderer,
    gpu_device: Option<&Gpu>,
    surface: Option<&SurfaceOfWindow>,
    output_clear_color: FColor,
    projection: Mat4,
    shadow_direction_count: u32,
    wall_pixels: &[u8],
    wall_picture_drawn_anew: bool,
    wall_picture_regions: &[IRect],
    camera: Camera2D,
) {
    let Some(gpu_device) = gpu_device else {
        return;
    };

    if wall_picture_drawn_anew {
        renderer.shadow.wall_picture_texture =
            upload_wall_picture_anew(gpu_device, renderer.shadow.wall_picture_format, wall_pixels);
    }

    let mut command_buffer =
        gpu_device
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("many_lights_demo game frame"),
            });

    let glows_uploaded = upload_to_instance_buffer(
        gpu_device,
        &mut renderer.light.glows_buffer,
        bytemuck::cast_slice(&renderer.light.glows),
    );
    let torches_uploaded = upload_to_instance_buffer(
        gpu_device,
        &mut renderer.light.torches_buffer,
        bytemuck::cast_slice(&renderer.light.torches),
    );
    let frames_uploaded = upload_to_instance_buffer(
        gpu_device,
        &mut renderer.composite.frames_buffer,
        bytemuck::cast_slice(&renderer.composite.frames),
    );
    let (sprites_uploaded, glyphs_uploaded) =
        upload_lists_of_overlay_pass(gpu_device, &mut renderer.overlay);
    upload_regions_of_wall_picture(
        &mut command_buffer,
        &mut renderer.shadow,
        gpu_device,
        wall_pixels,
        wall_picture_regions,
    );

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

    let (Some(bindings), Some(quad_geometry), Some(sampler)) = (
        renderer.bindings.as_ref(),
        renderer.quad_geometry.as_ref(),
        renderer.sampler.as_ref(),
    ) else {
        let _submission = gpu_device.queue.submit([gpu_frame.command_buffer.finish()]);
        return;
    };

    let glows_drawn = glows_uploaded && !renderer.light.glows.is_empty();
    let torches_drawn = torches_uploaded && !renderer.light.torches.is_empty();
    let first_row_of_the_glows: u32 = 0;
    let first_row_of_the_torches = u32::try_from(renderer.light.glows.len()).unwrap_or(u32::MAX);

    if let (Some(wall_picture_texture), Some(distance_buffer), Some(pipeline)) = (
        renderer.shadow.wall_picture_texture.as_ref(),
        renderer.shadow.distance_buffer.as_ref(),
        renderer.shadow.pipeline.as_ref(),
    ) && (glows_drawn || torches_drawn)
    {
        let distance_binding = create_buffer_bind_group(
            gpu_device,
            &bindings.shadow_distance_bind_group_layout,
            distance_buffer,
            "many_lights_demo shadow distances",
        );
        let wall_binding =
            wall_picture_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut shadow_pass =
            gpu_frame
                .command_buffer
                .begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("many_lights_demo shadow map"),
                    timestamp_writes: None,
                });
        shadow_pass.set_pipeline(pipeline);
        shadow_pass.set_bind_group(1, &distance_binding, &[]);

        if glows_drawn && let Some(glows_buffer) = renderer.light.glows_buffer.buffer.as_ref() {
            dispatch_shadows_of_lights(
                &mut shadow_pass,
                gpu_device,
                glows_buffer,
                u32::try_from(renderer.light.glows.len()).unwrap_or(0),
                first_row_of_the_glows,
                ALL_AROUND_BEAM_COSINE,
                shadow_direction_count,
                renderer.shadow.shadow_thread_count,
                renderer.shadow.shadow_step,
                &wall_binding,
                sampler,
                bindings,
                read_uniform_slot(bindings, UniformSlotKind::ShadowGlows),
            );
        }

        if torches_drawn && let Some(torches_buffer) = renderer.light.torches_buffer.buffer.as_ref()
        {
            dispatch_shadows_of_lights(
                &mut shadow_pass,
                gpu_device,
                torches_buffer,
                u32::try_from(renderer.light.torches.len()).unwrap_or(0),
                first_row_of_the_torches,
                renderer.light.torch_beam_cosine,
                shadow_direction_count,
                renderer.shadow.shadow_thread_count,
                renderer.shadow.shadow_step,
                &wall_binding,
                sampler,
                bindings,
                read_uniform_slot(bindings, UniformSlotKind::ShadowTorches),
            );
        }
    }

    if let Some(world_target) = renderer.world.target.as_ref() {
        let world_target_view = world_target.create_view(&wgpu::TextureViewDescriptor::default());
        let _world_pass = gpu_frame
            .command_buffer
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("many_lights_demo world"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &world_target_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(convert_fcolor_to_wgpu_color(
                            renderer.world.frame_clear_color,
                        )),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
    }

    let view_projection = calculate_view_projection(camera, projection);
    if let Some(light_target) = renderer.light.target.as_ref() {
        let light_target_view = light_target.create_view(&wgpu::TextureViewDescriptor::default());
        let mut light_pass =
            gpu_frame
                .command_buffer
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("many_lights_demo light"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &light_target_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(convert_fcolor_to_wgpu_color(
                                renderer.light.light_clear_color,
                            )),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });

        if let (Some(render_pipeline), Some(distance_buffer)) = (
            renderer.light.render_pipeline.as_ref(),
            renderer.shadow.distance_buffer.as_ref(),
        ) && (glows_drawn || torches_drawn)
        {
            light_pass.set_pipeline(render_pipeline);
            let distance_binding = create_buffer_bind_group(
                gpu_device,
                &bindings.distance_bind_group_layout,
                distance_buffer,
                "many_lights_demo shadow distances of the lights",
            );
            light_pass.set_bind_group(1, &distance_binding, &[]);

            if glows_drawn {
                renderer.light.pipeline = LightPipeline {
                    vertex_shader: ShaderLightVertex::new(view_projection),
                    fragment_shader: ShaderLightFragment::new(
                        shadow_direction_count,
                        first_row_of_the_glows,
                        ALL_AROUND_BEAM_COSINE,
                    ),
                };
                draw_lights_of_list(
                    &mut light_pass,
                    gpu_device,
                    quad_geometry,
                    renderer.light.glows_buffer.buffer.as_ref(),
                    renderer.light.glows.len(),
                    renderer.light.pipeline,
                    read_uniform_slot(bindings, UniformSlotKind::LightGlowsVertex),
                    read_uniform_slot(bindings, UniformSlotKind::LightGlowsFragment),
                );
            }

            if torches_drawn {
                renderer.light.pipeline = LightPipeline {
                    vertex_shader: ShaderLightVertex::new(view_projection),
                    fragment_shader: ShaderLightFragment::new(
                        shadow_direction_count,
                        first_row_of_the_torches,
                        renderer.light.torch_beam_cosine,
                    ),
                };
                draw_lights_of_list(
                    &mut light_pass,
                    gpu_device,
                    quad_geometry,
                    renderer.light.torches_buffer.buffer.as_ref(),
                    renderer.light.torches.len(),
                    renderer.light.pipeline,
                    read_uniform_slot(bindings, UniformSlotKind::LightTorchesVertex),
                    read_uniform_slot(bindings, UniformSlotKind::LightTorchesFragment),
                );
            }
        }
    }

    run_composite_pass(
        &mut gpu_frame,
        &renderer.composite,
        renderer.world.target.as_ref(),
        renderer.light.target.as_ref(),
        bindings,
        quad_geometry,
        sampler,
        gpu_device,
        output_clear_color,
        frames_uploaded,
    );

    renderer.overlay.pipeline = OverlayPipeline {
        vertex_shader: ShaderSpriteVertex::new(view_projection),
        fragment_shader: ShaderSpriteFragment {},
    };
    run_overlay_pass(
        &mut gpu_frame,
        &renderer.overlay,
        bindings.atlas_bind_group.as_ref(),
        Some(quad_geometry),
        wgpu::LoadOp::Load,
        sprites_uploaded,
        glyphs_uploaded,
        gpu_device,
        read_uniform_slot(bindings, UniformSlotKind::OverlayVertex),
    );

    copy_output_to_swapchain_and_submit(gpu_frame, gpu_device, surface);
}

/// Runs a tick of the game scene: the pause key pauses and continues the world, and while it
/// runs the inner walls move, the lights move, and the lights bounce off each other and off the
/// walls.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "the tick of the world runs in one place, as the Odin procedure does"
)]
#[expect(
    clippy::cognitive_complexity,
    reason = "the tick of the world runs in one place, as the Odin procedure does"
)]
pub(crate) fn scene_game_update(
    world_state: &mut SceneGameSimulationState,
    edge_thickness: i32,
    wall_speed_meters_per_second: i32,
    wall_reach_meters: i32,
    paused: bool,
    commands: &VecDeque<InputCommand>,
) -> SceneGameOutcome {
    world_state.collisions.events.clear();
    let (top_and_the_bottom_limit_of_the_walls, bottom_limit) =
        calculate_top_and_bottom_limit_of_walls(edge_thickness);
    let wall_distance_per_tick = calculate_distance_per_tick(wall_speed_meters_per_second);
    let wall_reach = wall_reach_meters;
    let top_limit = top_and_the_bottom_limit_of_the_walls;
    let mut paused = paused;
    for command in commands {
        match command {
            InputCommand::RequestPauseOnOff => paused = !paused,
            InputCommand::QuitRequested
            | InputCommand::SceneStartupStartMenuChosen
            | InputCommand::SceneStartupStartMenuPointed
            | InputCommand::SceneStartupStartMenuSelected
            | InputCommand::RequestCloseWindow
            | InputCommand::WindowResized => {}
        }
    }

    if paused {
        return SceneGameOutcome::new(paused);
    }

    let first_moving_wall = EDGE_WALL_MAX.min(world_state.wall_count);
    let moving_walls = world_state
        .walls
        .get_mut(first_moving_wall..world_state.wall_count)
        .unwrap_or_default();
    for moving_wall in moving_walls {
        let y_next = moving_wall.collider.y + moving_wall.direction as i32 * wall_distance_per_tick;
        let y_min = (moving_wall.start_y - wall_reach).max(top_limit);
        let y_max = (moving_wall.start_y + wall_reach).min(bottom_limit - moving_wall.collider.h);
        if y_next <= y_min {
            moving_wall.collider.y = y_min;
            moving_wall.direction = WallDirectionKind::Down;
        } else if y_next >= y_max {
            moving_wall.collider.y = y_max;
            moving_wall.direction = WallDirectionKind::Up;
        } else {
            moving_wall.collider.y = y_next;
        }
    }

    let lights_of_the_world = world_state
        .lights
        .get_mut(..world_state.light_count)
        .unwrap_or_default();
    for light in lights_of_the_world.iter_mut() {
        let distance_per_tick_of_the_light = IVec2::new(
            calculate_distance_per_tick(light.velocity.x),
            calculate_distance_per_tick(light.velocity.y),
        );
        light.collider_moved =
            calculate_collider_moved_by_distance(light.collider, distance_per_tick_of_the_light);
        light.collider_bounced = light.collider_moved;
        light.velocity_bounced = light.velocity;
    }

    let cell_size = GRID_CELL_SIZE;
    let grid_size = IVec2::new(GRID_COLUMN_MAX, GRID_ROW_MAX);
    let result_grid = &mut world_state.grid;
    for cell in &mut result_grid.cells {
        cell.fill = 0;
    }
    for light in lights_of_the_world.iter() {
        let (first_cell, last_cell) =
            calculate_cells_of_collider(light.collider_moved, cell_size, grid_size);
        for row in first_cell.y..=last_cell.y {
            for column in first_cell.x..=last_cell.x {
                let Some(index_of_the_cell) = get_cell_index(IVec2::new(column, row), grid_size)
                else {
                    continue;
                };

                if let Some(cell) = result_grid.cells.get_mut(index_of_the_cell) {
                    cell.fill += 1;
                }
            }
        }
    }

    let mut cell_start = 0;
    for cell in &mut result_grid.cells {
        cell.start = cell_start;
        cell_start += cell.fill;
        cell.fill = 0;
    }

    for (light_id, light) in lights_of_the_world.iter().enumerate() {
        let (first_cell, last_cell) =
            calculate_cells_of_collider(light.collider_moved, cell_size, grid_size);
        for row in first_cell.y..=last_cell.y {
            for column in first_cell.x..=last_cell.x {
                let Some(index_of_the_cell) = get_cell_index(IVec2::new(column, row), grid_size)
                else {
                    continue;
                };

                let Some(cell) = result_grid.cells.get_mut(index_of_the_cell) else {
                    continue;
                };

                if let Some(entry) = result_grid.entries.get_mut(cell.start + cell.fill) {
                    *entry = light_id;
                }
                cell.fill += 1;
            }
        }
    }

    let colliders_of_the_walls: Vec<IRect> = world_state
        .walls
        .get(..world_state.wall_count)
        .unwrap_or_default()
        .iter()
        .map(|wall| wall.collider)
        .collect();
    let cells = &world_state.grid.cells;
    let entries = &world_state.grid.entries;
    let result_events = &mut world_state.collisions.events;

    for (cell, grid_cell) in cells.iter().enumerate() {
        let first = grid_cell.start;
        let last = grid_cell.start + grid_cell.fill;
        for position in first..last {
            let Some(&light_id) = entries.get(position) else {
                continue;
            };
            for other_position in position + 1..last {
                let Some(&other_id) = entries.get(other_position) else {
                    continue;
                };
                let (Some(light), Some(other)) = (
                    lights_of_the_world.get(light_id),
                    lights_of_the_world.get(other_id),
                ) else {
                    continue;
                };
                let collider_of_the_light = light.collider_moved;
                let collider_of_the_other = other.collider_moved;
                if !check_collision_recs(collider_of_the_light, collider_of_the_other) {
                    continue;
                }

                let irect_of_system_find_collisions_of_lights =
                    get_collision_rec(collider_of_the_light, collider_of_the_other);

                let corner = IVec2::new(
                    irect_of_system_find_collisions_of_lights.x,
                    irect_of_system_find_collisions_of_lights.y,
                );
                let cell_of_the_coordinate_column =
                    calculate_cell_of_coordinate(corner.x, cell_size, grid_size.x);
                let cell_of_the_coordinate_row =
                    calculate_cell_of_coordinate(corner.y, cell_size, grid_size.y);

                let Some(index_of_the_cell) = get_cell_index(
                    IVec2::new(cell_of_the_coordinate_column, cell_of_the_coordinate_row),
                    grid_size,
                ) else {
                    continue;
                };
                if index_of_the_cell != cell {
                    continue;
                }

                record_collision_of_lights(
                    result_events,
                    CollisionKind::TwoLights,
                    light_id,
                    other_id,
                    irect_of_system_find_collisions_of_lights.w,
                    irect_of_system_find_collisions_of_lights.h,
                );
            }
        }
    }

    for (light_id, light) in lights_of_the_world.iter().enumerate() {
        let collider = light.collider_moved;
        for (wall_id, wall) in colliders_of_the_walls.iter().enumerate() {
            if !check_collision_recs(collider, *wall) {
                continue;
            }

            let irect_of_system_find_collisions_of_lights = get_collision_rec(collider, *wall);

            record_collision_of_lights(
                result_events,
                CollisionKind::LightAndWall,
                light_id,
                wall_id,
                irect_of_system_find_collisions_of_lights.w,
                irect_of_system_find_collisions_of_lights.h,
            );
        }
    }

    for collision_event in &world_state.collisions.events {
        match collision_event.collision_kind {
            CollisionKind::TwoLights => {
                let light_id = collision_event.light_id;
                let other_id = collision_event.other_id;
                let axis_kind = collision_event.axis_kind;
                let overlap = collision_event.overlap;
                let (Some(&other), Some(&light)) = (
                    lights_of_the_world.get(other_id),
                    lights_of_the_world.get(light_id),
                ) else {
                    continue;
                };
                let irect_other = other.collider_bounced;
                let velocity_other = other.velocity_bounced;
                let irect_light = light.collider_bounced;
                let velocity_light = light.velocity_bounced;
                let corner_other = IVec2::new(irect_other.x, irect_other.y);
                let other_position = read_component_of_axis(corner_other, axis_kind);
                let corner_light = IVec2::new(irect_light.x, irect_light.y);
                let light_position = read_component_of_axis(corner_light, axis_kind);
                let light_is_first = light_position < other_position
                    || (light_position == other_position && light_id < other_id);
                let light_share = overlap / 2;

                let mut light_distance = IVec2::ZERO;
                write_component_of_axis(
                    &mut light_distance,
                    axis_kind,
                    if light_is_first {
                        -light_share
                    } else {
                        light_share
                    },
                );
                if let Some(result_light) = lights_of_the_world.get_mut(light_id) {
                    result_light.collider_bounced =
                        calculate_collider_moved_by_distance(irect_light, light_distance);
                }
                let other_share = overlap - light_share;
                let mut other_distance = IVec2::ZERO;
                write_component_of_axis(
                    &mut other_distance,
                    axis_kind,
                    if light_is_first {
                        other_share
                    } else {
                        -other_share
                    },
                );
                if let Some(result_light) = lights_of_the_world.get_mut(other_id) {
                    result_light.collider_bounced =
                        calculate_collider_moved_by_distance(irect_other, other_distance);
                }
                let velocity_light_on_the_axis = read_component_of_axis(velocity_light, axis_kind);
                let velocity_other_on_the_axis = read_component_of_axis(velocity_other, axis_kind);
                let approaching = if light_is_first {
                    velocity_light_on_the_axis > velocity_other_on_the_axis
                } else {
                    velocity_light_on_the_axis < velocity_other_on_the_axis
                };
                if approaching {
                    if let Some(result_light) = lights_of_the_world.get_mut(light_id) {
                        write_component_of_axis(
                            &mut result_light.velocity_bounced,
                            axis_kind,
                            velocity_other_on_the_axis,
                        );
                    }
                    if let Some(result_light) = lights_of_the_world.get_mut(other_id) {
                        write_component_of_axis(
                            &mut result_light.velocity_bounced,
                            axis_kind,
                            velocity_light_on_the_axis,
                        );
                    }
                }
            }
            CollisionKind::LightAndWall => {
                let light_id = collision_event.light_id;
                let other_id = collision_event.other_id;
                let axis_kind = collision_event.axis_kind;
                let overlap = collision_event.overlap;
                let (Some(&irect_wall), Some(&light)) = (
                    colliders_of_the_walls.get(other_id),
                    lights_of_the_world.get(light_id),
                ) else {
                    continue;
                };
                let irect_light = light.collider_bounced;
                let velocity_light = light.velocity_bounced;
                let center_twice_of_the_irect_on_the_axis_wall =
                    calculate_center_twice_of_irect_on_axis(irect_wall, axis_kind);

                let center_twice_of_the_irect_on_the_axis_light =
                    calculate_center_twice_of_irect_on_axis(irect_light, axis_kind);
                let direction: i32 = if center_twice_of_the_irect_on_the_axis_light
                    < center_twice_of_the_irect_on_the_axis_wall
                {
                    -1
                } else {
                    1
                };
                let mut distance = IVec2::ZERO;
                write_component_of_axis(&mut distance, axis_kind, direction * overlap);
                if let Some(result_light) = lights_of_the_world.get_mut(light_id) {
                    result_light.collider_bounced =
                        calculate_collider_moved_by_distance(irect_light, distance);
                    write_component_of_axis(
                        &mut result_light.velocity_bounced,
                        axis_kind,
                        direction * read_component_of_axis(velocity_light, axis_kind).abs(),
                    );
                }
            }
        }
    }

    for light in lights_of_the_world.iter_mut() {
        light.collider = light.collider_bounced;
        light.velocity = light.velocity_bounced;
    }

    SceneGameOutcome::new(paused)
}

/// Makes the inner walls start where they stand, heading up.
pub(crate) fn set_start_of_inner_walls(walls: &mut [Wall]) {
    for wall in walls.iter_mut().skip(EDGE_WALL_MAX) {
        wall.start_y = wall.collider.y;
        wall.direction = WallDirectionKind::Up;
    }
}

/// Sets up a new world from the seed of the settings: the edge walls, one fixed and the other
/// inner walls at random free places, and the lights at random free places with random
/// velocities, each with the reach of its light id.
#[expect(
    clippy::too_many_lines,
    reason = "the new world is set up in one place, as the Odin procedure does"
)]
#[expect(
    clippy::cast_sign_loss,
    reason = "the cave holds a positive count of places of lights"
)]
#[expect(
    clippy::useless_let_if_seq,
    reason = "the sizes of the walls are found as the Odin procedure finds them"
)]
pub(crate) fn set_up_a_new_world_scene_game(
    world_state: &mut SceneGameSimulationState,
    game_settings: GameSettings,
) {
    let mut generator = DefaultRandomState::new(game_settings.seed);

    let edge_places = [
        IRect::new(0, 0, CAVE_WIDTH, game_settings.edge_thickness),
        IRect::new(
            0,
            CAVE_HEIGHT - game_settings.edge_thickness,
            CAVE_WIDTH,
            game_settings.edge_thickness,
        ),
        IRect::new(0, 0, game_settings.edge_thickness, CAVE_HEIGHT),
        IRect::new(
            CAVE_WIDTH - game_settings.edge_thickness,
            0,
            game_settings.edge_thickness,
            CAVE_HEIGHT,
        ),
    ];
    let mut walls = [Wall::default(); WALL_MAX];
    for (wall, place) in walls.iter_mut().zip(edge_places) {
        *wall = Wall::new(place);
    }

    if let Some(wall) = walls.get_mut(EDGE_WALL_MAX) {
        const FIXED_WALL_PLACE: i32 = METER;
        *wall = Wall::new(IRect::new(
            FIXED_WALL_PLACE,
            FIXED_WALL_PLACE,
            game_settings.wall_length,
            game_settings.wall_thickness,
        ));
    }

    let mut every_entity_placed = true;

    const RANDOM_WALL_FIRST_ID: usize = EDGE_WALL_MAX + 1;
    let mut wall_count = RANDOM_WALL_FIRST_ID;
    for wall_id in RANDOM_WALL_FIRST_ID..WALL_MAX {
        let mut size = IVec2::new(game_settings.wall_length, game_settings.wall_thickness);
        if wall_id - RANDOM_WALL_FIRST_ID < (WALL_MAX - RANDOM_WALL_FIRST_ID) / 2 {
            size = IVec2::new(game_settings.wall_thickness, game_settings.wall_length);
        }

        let walls_placed: Vec<IRect> = walls
            .get(EDGE_WALL_MAX..wall_count)
            .unwrap_or_default()
            .iter()
            .map(|wall| wall.collider)
            .collect();
        let Some(irect_collider) = create_a_collider_at_a_free_place(
            &mut generator,
            size,
            &walls_placed,
            &[],
            &[],
            IVec2::new(0, 0),
            0,
            game_settings.placement_tries,
            game_settings.edge_thickness,
        ) else {
            every_entity_placed = false;
            continue;
        };

        if let Some(wall) = walls.get_mut(wall_count) {
            *wall = Wall::new(irect_collider);
        }
        wall_count += 1;
    }

    world_state.walls = walls;
    world_state.wall_count = wall_count;
    set_start_of_inner_walls(
        world_state
            .walls
            .get_mut(..world_state.wall_count)
            .unwrap_or_default(),
    );
    let walls_of_place_lights: Vec<IRect> = world_state
        .walls
        .get(..world_state.wall_count)
        .unwrap_or_default()
        .iter()
        .map(|wall| wall.collider)
        .collect();
    let edge_thickness = game_settings.edge_thickness;
    let light_size = game_settings.light_size;
    let light_speed_fastest_meters_per_second = game_settings.light_speed_fastest_meters_per_second;
    let light_speed_slowest_meters_per_second = game_settings.light_speed_slowest_meters_per_second;
    let placement_tries = game_settings.placement_tries;
    world_state.light_count = 0;
    let place_column_max = CAVE_WIDTH / light_size;
    let place_row_max = CAVE_HEIGHT / light_size;
    let place_max = (place_column_max * place_row_max) as usize;
    let place_size = IVec2::new(place_column_max, place_row_max);

    let mut places: Vec<PlaceOfLights> = Vec::new();
    if let Err(places_error) = places.try_reserve_exact(place_max) {
        tracing::warn!(
            "many_lights_demo | the lights of the places of the new world were not allocated: {places_error}"
        );
        return;
    }
    places.resize(place_max, PlaceOfLights::default());

    let light_reaches = calculate_reaches_of_lights();
    let mut light_colliders: Vec<IRect> = Vec::with_capacity(LIGHT_MAX);
    for _ in 0..LIGHT_MAX {
        let light_id = world_state.light_count;
        let Some(irect) = create_a_collider_at_a_free_place(
            &mut generator,
            IVec2::new(light_size, light_size),
            &walls_of_place_lights,
            &light_colliders,
            &places,
            place_size,
            light_size,
            placement_tries,
            edge_thickness,
        ) else {
            every_entity_placed = false;
            continue;
        };

        let (first_cell, last_cell) = calculate_cells_of_collider(irect, light_size, place_size);
        for row in first_cell.y..=last_cell.y {
            for column in first_cell.x..=last_cell.x {
                let Some(index_of_the_cell) = get_cell_index(IVec2::new(column, row), place_size)
                else {
                    continue;
                };

                let Some(place) = places.get_mut(index_of_the_cell) else {
                    continue;
                };
                if let Some(light_of_the_place) = place.light_ids.get_mut(place.light_count) {
                    *light_of_the_place = light_id;
                }
                place.light_count += 1;
            }
        }

        let mut velocity = IVec2::ZERO;

        const AXIS_KINDS: [AxisKind; 2] = [AxisKind::X, AxisKind::Y];
        for axis_kind in AXIS_KINDS {
            let random_number_between = get_random_i32_between(
                light_speed_slowest_meters_per_second,
                light_speed_fastest_meters_per_second,
                &mut generator,
            );
            let sign: i32 = if get_random_i32_between(0, 1, &mut generator) == 0 {
                -1
            } else {
                1
            };
            write_component_of_axis(&mut velocity, axis_kind, sign * random_number_between);
        }

        let reach = light_reaches.get(light_id).copied().unwrap_or_default();
        if let Some(light) = world_state.lights.get_mut(light_id) {
            *light = Light::new(irect, velocity, reach);
        }
        world_state.light_count = light_id + 1;
        light_colliders.push(irect);
    }

    if !every_entity_placed {
        tracing::warn!(
            "many_lights_demo | not every wall and light of the new world found a free place, it holds {} of the {WALL_MAX} walls and {} of the {LIGHT_MAX} lights",
            world_state.wall_count,
            world_state.light_count
        );
    }
}

/// Lights the floor with the light texture into the final frame texture, in a pass that clears
/// the final frame texture also without frames, and ends when this returns.
#[expect(
    clippy::too_many_arguments,
    reason = "the pass reads the frame, the composite pass, the frame textures and what the pipelines share"
)]
fn run_composite_pass(
    gpu_frame: &mut GpuFrame,
    composite: &CompositePass,
    world_target: Option<&wgpu::Texture>,
    light_target: Option<&wgpu::Texture>,
    bindings: &BindingsOfRenderer,
    quad_geometry: &QuadGeometry,
    sampler: &wgpu::Sampler,
    gpu_device: &Gpu,
    output_clear_color: FColor,
    frames_uploaded: bool,
) {
    let mut composite_pass =
        gpu_frame
            .command_buffer
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("many_lights_demo composite"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &gpu_frame.output_texture,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(convert_fcolor_to_wgpu_color(output_clear_color)),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
    if let (
        Some(render_pipeline),
        Some(world_target),
        Some(light_target),
        Some(fragment_uniform_slot),
    ) = (
        composite.render_pipeline.as_ref(),
        world_target,
        light_target,
        read_uniform_slot(bindings, UniformSlotKind::CompositeFragment),
    ) && frames_uploaded
        && !composite.frames.is_empty()
    {
        composite_pass.set_pipeline(render_pipeline);
        let frame_and_light_bindings = create_frame_and_light_bind_group(
            gpu_device,
            &bindings.frame_and_light_bind_group_layout,
            world_target,
            light_target,
            sampler,
        );
        composite_pass.set_bind_group(1, &frame_and_light_bindings, &[]);
        push_shaders_of_pipeline(
            &gpu_device.queue,
            None,
            bytemuck::bytes_of(&composite.pipeline.vertex_shader),
            Some(fragment_uniform_slot),
            bytemuck::bytes_of(&composite.pipeline.fragment_shader),
        );
        composite_pass.set_bind_group(2, &fragment_uniform_slot.bind_group, &[]);
        draw_instances_of_list(
            &mut composite_pass,
            quad_geometry,
            composite.frames_buffer.buffer.as_ref(),
            composite.frames.len(),
        );
    }
}

/// Returns the angle between two angles at `t`, along the shorter way round, as `angle_lerp` of
/// the Odin core library computes it.
#[must_use]
#[expect(
    clippy::suboptimal_flops,
    reason = "the Odin core library multiplies and adds in two steps, which round apart; a fused multiply-add rounds once and gives other angles"
)]
fn lerp_angle(a: f32, b: f32, t: f32) -> f32 {
    let wrap = |x: f32, y: f32| -> f32 {
        let mut tmp = x % y;
        if tmp < 0.0 {
            tmp += y;
        }
        if (tmp - y).abs() <= 0.0 { 0.0 } else { tmp }
    };
    let dist = wrap(b - a, std::f32::consts::TAU);
    let angle_diff = wrap(dist * 2.0, std::f32::consts::TAU) - dist;

    a + angle_diff * t
}

/// Returns the angle of the vector `(x, y)` from the x axis in radians, as `atan2` of the Odin
/// core library computes it for f32: in f64 with the series of Cephes, rounded to f32.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "the Odin core library rounds the angle it finds in f64 to f32"
)]
fn calculate_atan2_as_odin(y: f32, x: f32) -> f32 {
    calculate_atan2_f64_as_odin(f64::from(y), f64::from(x)) as f32
}

/// Returns the angle of the vector `(x, y)` from the x axis in radians, as `atan2` of the Odin
/// core library computes it for f64, with its special cases for zeros, infinities and NaN.
#[must_use]
fn calculate_atan2_f64_as_odin(y: f64, x: f64) -> f64 {
    use std::f64::consts::PI;

    if y.is_nan() || x.is_nan() {
        return f64::NAN;
    }
    if y == 0.0 {
        if x >= 0.0 && !x.is_sign_negative() {
            return 0.0_f64.copysign(y);
        }
        return PI.copysign(y);
    }
    if x == 0.0 {
        return (PI / 2.0).copysign(y);
    }
    if x.is_infinite() {
        if x.is_sign_positive() {
            if y.is_infinite() {
                return (PI / 4.0).copysign(y);
            }
            return 0.0_f64.copysign(y);
        }
        if y.is_infinite() {
            return (3.0 * PI / 4.0).copysign(y);
        }
        return PI.copysign(y);
    }
    if y.is_infinite() {
        return (PI / 2.0).copysign(y);
    }

    let q = calculate_atan_as_odin(y / x);
    if x < 0.0 {
        if y > 0.0 {
            return q + PI;
        }
        return q - PI;
    }

    q
}

/// Returns the arctangent of a number in radians, as the Odin core library computes it: the
/// reduced arctangent of its magnitude with the sign of the number.
#[must_use]
fn calculate_atan_as_odin(x: f64) -> f64 {
    if x == 0.0 {
        return x;
    }
    if x > 0.0 {
        return reduce_atan_as_odin(x);
    }

    -reduce_atan_as_odin(-x)
}

/// Returns the arctangent of a positive number in radians, as the Odin core library computes
/// it: the series of Cephes on the number reduced to a small range.
#[must_use]
fn reduce_atan_as_odin(x: f64) -> f64 {
    use std::f64::consts::PI;

    if x <= 0.66 {
        return calculate_series_of_atan_as_odin(x);
    }

    const MORE_BITS: f64 = 6.123_233_995_736_766e-17;
    const TAN3PI08: f64 = 2.414_213_562_373_095;
    if x > TAN3PI08 {
        return PI / 2.0 - calculate_series_of_atan_as_odin(1.0 / x) + MORE_BITS;
    }

    const HALF_OF_MORE_BITS: f64 = 0.5 * MORE_BITS;
    PI / 4.0 + calculate_series_of_atan_as_odin((x - 1.0) / (x + 1.0)) + HALF_OF_MORE_BITS
}

/// Returns the arctangent of a small number in radians from the rational series of Cephes, as
/// the Odin core library computes it.
#[must_use]
#[expect(
    clippy::suboptimal_flops,
    reason = "the Odin core library multiplies and adds in two steps, which round apart; a fused multiply-add rounds once and gives other angles"
)]
fn calculate_series_of_atan_as_odin(x: f64) -> f64 {
    let z = x * x;

    const P0: f64 = -8.750_608_600_031_904e-1;
    const P1: f64 = -1.615_753_718_733_365_2e1;
    const P2: f64 = -7.500_855_792_314_705e1;
    const P3: f64 = -1.228_866_684_490_136_1e2;
    const P4: f64 = -6.485_021_904_942_025e1;
    const Q0: f64 = 2.485_846_490_142_306_2e1;
    const Q1: f64 = 1.650_270_098_316_988_5e2;
    const Q2: f64 = 4.328_810_604_912_902_7e2;
    const Q3: f64 = 4.853_903_996_359_137e2;
    const Q4: f64 = 1.945_506_571_482_614e2;
    let z = z * ((((P0 * z + P1) * z + P2) * z + P3) * z + P4)
        / (((((z + Q0) * z + Q1) * z + Q2) * z + Q3) * z + Q4);

    x * z + x
}

/// Returns the component of a vector on an axis.
#[must_use]
const fn read_component_of_axis(vector: IVec2, axis_kind: AxisKind) -> i32 {
    match axis_kind {
        AxisKind::X => vector.x,
        AxisKind::Y => vector.y,
    }
}

/// Writes a value to the component of a vector on an axis.
const fn write_component_of_axis(vector: &mut IVec2, axis_kind: AxisKind, value: i32) {
    match axis_kind {
        AxisKind::X => vector.x = value,
        AxisKind::Y => vector.y = value,
    }
}

#[cfg(test)]
#[path = "scene_game_integration_tests.rs"]
mod integration_tests;

#[cfg(test)]
#[path = "scene_game_scene_tests.rs"]
mod scene_tests;

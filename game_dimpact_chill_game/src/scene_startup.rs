//! The startup scene: the title, the bouncing dimpact logo, the parade of the player and the
//! enemies, and the menu.

use std::collections::VecDeque;

use fenrir_utils::graphics::{Gpu, NO_TINT_COLOR, SpriteInstance, upload_to_instance_buffer};
use fenrir_utils::math::{
    METER, calculate_distance_per_tick, calculate_screen_rect_in_world, convert_irect_to_frect,
};
use fenrir_utils::physics::{TICKS_PER_SECOND, check_collision_frecs};
use fenrir_utils::types::{Camera2D, FColor, FRect};
use glam::{IVec2, Mat4, Vec2};
use winit::window::Window;

use crate::DebugInfo;
use crate::atlas_sprites_generated::frame_of_sprite;
use crate::core_entities::{EnemyKind, read_of_enemy_kind};
use crate::core_graphics::{Font, Logo, Renderer, SpritePipeline, SurfaceOfWindow};
use crate::core_input::InputCommand;
use crate::core_rendering::{
    ATLAS_INDEX, DIMPACT_LOGO_ID, ENEMY_ATLAS_SPRITES, ENEMY_COLOR, FONT_COUNT, LOGO_MAX,
    LoadOpKind, PIXELS_PER_METER, PLAYER_ATLAS_SPRITE, PLAYER_COLOR, TEXT_FONT_ID, begin_frame,
    calculate_frect_of_beating_collider, calculate_lerp, calculate_progress_of_animation,
    calculate_tilt_of_walking_player, calculate_view_projection, draw_debug_interface_pass,
    draw_text_ex, draw_texture_dest, draw_texture_ex, draw_texture_pro, draw_title_of_screen,
    draw_ui_pass, end_frame,
};
use crate::shaders::ShaderSpriteVertex;
use crate::{
    MENU_CHOICE_KIND_COUNT, MENU_CHOICE_KINDS, MenuChoiceKind, calculate_index_of_menu_choice,
    read_of_menu_choice_kind,
};

/// The ticks of one bounce of the logo.
pub(crate) const LOGO_BOUNCE_PERIOD_TICKS: i32 = 8 * TICKS_PER_SECOND / 5;
/// The speed of the parade in meters per second.
pub(crate) const PARADE_SPEED_METERS_PER_SECOND: i32 = METER / 2;
/// How many walk in the parade: the player and the enemies.
pub(crate) const PARADE_WALKER_COUNT: usize = 4;
/// Who walks in the parade, in the order they walk: the player first and the enemies behind.
pub(crate) const PARADE_WALKER_KINDS: [ParadeWalkerKind; PARADE_WALKER_COUNT] = [
    ParadeWalkerKind::Player,
    ParadeWalkerKind::Enemy(EnemyKind::Slime),
    ParadeWalkerKind::Enemy(EnemyKind::Skeleton),
    ParadeWalkerKind::Enemy(EnemyKind::Necromancer),
];

/// Who walks in the parade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ParadeWalkerKind {
    /// The player, who walks first.
    Player,
    /// An enemy of a kind.
    Enemy(EnemyKind),
}

/// A walker of the parade: who it is, its size, the gap behind it and where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WalkerOfParade {
    /// Who walks.
    pub(crate) kind: ParadeWalkerKind,
    /// The size of the walker in world units.
    pub(crate) size: i32,
    /// The gap behind the walker in world units.
    pub(crate) gap: i32,
    /// The left of the walker in world units.
    pub(crate) x: i32,
}

/// Where the walkers of the parade are and which way they walk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ParadeWalk {
    /// The walkers, in the order they walk.
    pub(crate) walkers: [WalkerOfParade; PARADE_WALKER_COUNT],
    /// Whether the parade walks to the right.
    pub(crate) walks_to_the_right: bool,
}

impl ParadeWalk {
    /// Creates a walk of the parade.
    #[must_use]
    pub(crate) const fn new(
        walkers: [WalkerOfParade; PARADE_WALKER_COUNT],
        walks_to_the_right: bool,
    ) -> Self {
        Self {
            walkers,
            walks_to_the_right,
        }
    }
}

/// The state of the startup scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SceneStartupState {
    /// The world of the scene.
    pub(crate) world_state: SceneStartupSimulationState,
}

/// The world of the startup scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SceneStartupSimulationState {
    /// The tick of the parade.
    pub(crate) parade_tick: i32,
}

/// An item of the menu of the startup scene: its text and where it lies.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct MenuChoice {
    /// The text of the item.
    pub(crate) text: &'static str,
    /// Where the item lies, worked out from its text when the game is set up.
    pub(crate) place: FRect,
}

/// The look of the startup scene.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct SceneStartupLook {
    /// The items of the menu, one per menu choice in the order of the enum.
    pub(crate) menu_choices: [MenuChoice; MENU_CHOICE_KIND_COUNT],
}

impl SceneStartupLook {
    /// Creates the look of the startup scene.
    #[must_use]
    pub(crate) const fn new(menu_choices: [MenuChoice; MENU_CHOICE_KIND_COUNT]) -> Self {
        Self { menu_choices }
    }
}

/// What a tick of the startup scene asks of the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SceneStartupResult {
    /// The marked menu item.
    pub(crate) menu_choice: MenuChoiceKind,
    /// Whether the marked menu item is chosen.
    pub(crate) menu_chosen: bool,
}

impl SceneStartupResult {
    /// Creates the result of a tick of the startup scene.
    #[must_use]
    pub(crate) const fn new(menu_choice: MenuChoiceKind, menu_chosen: bool) -> Self {
        Self {
            menu_choice,
            menu_chosen,
        }
    }
}

/// Returns how high the logo bounces at a tick of the parade, eased in and out.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "a tick of the period of the bounce is a few dozen"
)]
#[expect(
    clippy::useless_let_if_seq,
    reason = "the values are set as the Odin procedure sets them"
)]
#[expect(
    clippy::suboptimal_flops,
    reason = "the multiply and the add round apart, as in the Odin code"
)]
pub(crate) fn calculate_bounce_of_logo(parade_tick: i32) -> f32 {
    let tick_of_the_period = parade_tick.rem_euclid(LOGO_BOUNCE_PERIOD_TICKS);
    let share_of_the_period = tick_of_the_period as f32 / LOGO_BOUNCE_PERIOD_TICKS as f32;
    let mut share_there_and_back = 2.0 * share_of_the_period;
    if share_of_the_period > 0.5 {
        share_there_and_back = 2.0 - 2.0 * share_of_the_period;
    }

    const LOGO_BOUNCE_HEIGHT: f32 = 12.0;
    LOGO_BOUNCE_HEIGHT * calculate_ease_in_out_quad(share_there_and_back)
}

/// Returns where the walkers of the parade are at a tick: the parade walks to the right over the
/// screen, waits, walks back to the left and waits again. The player has the size of the player
/// and every enemy the size of an enemy.
///
/// Returns `None` while the parade waits off the screen.
#[must_use]
pub(crate) fn calculate_xs_of_parade(
    parade_tick: i32,
    width_of_the_screen: i32,
    player_size: i32,
    enemy_size: i32,
) -> Option<ParadeWalk> {
    let mut walkers = PARADE_WALKER_KINDS.map(|kind| WalkerOfParade {
        kind,
        size: match kind {
            ParadeWalkerKind::Player => player_size,
            ParadeWalkerKind::Enemy(_) => enemy_size,
        },
        gap: 0,
        x: 0,
    });
    for (index, walker) in walkers.iter_mut().enumerate() {
        if index == 0 {
            const PARADE_GAP_BEHIND_THE_PLAYER: i32 = 32 * METER / 100;
            walker.gap = PARADE_GAP_BEHIND_THE_PLAYER;
        } else if index < PARADE_WALKER_COUNT - 1 {
            const PARADE_GAP_BETWEEN_THE_ENEMIES: i32 = 6 * METER / 100;
            walker.gap = PARADE_GAP_BETWEEN_THE_ENEMIES;
        }
    }

    let length_of_the_parade: i32 = walkers.iter().map(|walker| walker.size + walker.gap).sum();

    let distance_per_tick_of_the_parade =
        calculate_distance_per_tick(PARADE_SPEED_METERS_PER_SECOND);

    let distance_of_a_walk = width_of_the_screen + length_of_the_parade;
    let ticks_of_a_walk = (distance_of_a_walk + distance_per_tick_of_the_parade - 1)
        / distance_per_tick_of_the_parade;

    const PARADE_WAIT_TICKS: i32 = 2 * TICKS_PER_SECOND;
    let ticks_of_a_round = 2 * (ticks_of_a_walk + PARADE_WAIT_TICKS);
    let tick_of_the_round = parade_tick.rem_euclid(ticks_of_a_round);
    let start_of_the_walk_back = ticks_of_a_walk + PARADE_WAIT_TICKS;

    if tick_of_the_round < ticks_of_a_walk {
        let right_of_the_parade = tick_of_the_round * distance_per_tick_of_the_parade;
        let mut x = right_of_the_parade;
        for walker in &mut walkers {
            x -= walker.size;
            walker.x = x;
            x -= walker.gap;
        }

        return Some(ParadeWalk::new(walkers, true));
    }

    if tick_of_the_round >= start_of_the_walk_back
        && tick_of_the_round < start_of_the_walk_back + ticks_of_a_walk
    {
        let mut x = width_of_the_screen
            - (tick_of_the_round - start_of_the_walk_back) * distance_per_tick_of_the_parade;
        for walker in &mut walkers {
            walker.x = x;
            x += walker.size + walker.gap;
        }

        return Some(ParadeWalk::new(walkers, false));
    }

    None
}

/// Adds the sprites of the startup scene: the bouncing logo, the title, the parade and the menu.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
#[expect(
    clippy::too_many_lines,
    reason = "the scene is drawn in one procedure, as in the Odin code"
)]
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "the places of the projection and of the parade are far below the size where f32 loses whole units"
)]
#[expect(
    clippy::useless_let_if_seq,
    reason = "the values are set as the Odin procedure sets them"
)]
pub(crate) fn scene_startup_draw(
    ui_camera: &mut Camera2D,
    ui_sprites: &mut Vec<SpriteInstance>,
    layer_size: IVec2,
    parade_tick: i32,
    parade_tick_of_the_previous_tick: Option<i32>,
    alpha: f32,
    title: &str,
    title_y: f32,
    title_color: FColor,
    marked_color: FColor,
    unmarked_color: FColor,
    startup_look: SceneStartupLook,
    menu_choice: MenuChoiceKind,
    animation_ticks: i32,
    enemy_size: i32,
    player_size: i32,
    camera: Camera2D,
    logos: &[Logo; LOGO_MAX],
    projection_size: IVec2,
    fonts: &[Font; FONT_COUNT],
) {
    *ui_camera = camera;
    let screen_rect = convert_irect_to_frect(
        calculate_screen_rect_in_world(camera, projection_size).unwrap_or_default(),
        1,
    );

    let size_of_the_dimpact_logo = logos
        .get(DIMPACT_LOGO_ID.0)
        .map_or(IVec2::ZERO, |logo| logo.size);

    const DIMPACT_LOGO_ENLARGEMENT: f32 = 3.0;
    const LOGO_SCALE: f32 = 8.0;
    const SCALE_OF_THE_DIMPACT_LOGO: f32 = DIMPACT_LOGO_ENLARGEMENT / LOGO_SCALE;
    let height_of_the_dimpact_logo = size_of_the_dimpact_logo.y as f32 * SCALE_OF_THE_DIMPACT_LOGO;
    let mut bounce_of_the_dimpact_logo = calculate_bounce_of_logo(parade_tick);
    if let Some(parade_tick_previous) = parade_tick_of_the_previous_tick {
        bounce_of_the_dimpact_logo = calculate_lerp(
            calculate_bounce_of_logo(parade_tick_previous),
            bounce_of_the_dimpact_logo,
            alpha,
        );
    }

    const LOGO_MARGIN_BOTTOM: f32 = 20.0;
    const LOGO_MARGIN_LEFT: f32 = 20.0;
    let frect_of_the_dimpact_logo = FRect::new(
        LOGO_MARGIN_LEFT,
        projection_size.y as f32
            - LOGO_MARGIN_BOTTOM
            - height_of_the_dimpact_logo
            - bounce_of_the_dimpact_logo,
        size_of_the_dimpact_logo.x as f32 * SCALE_OF_THE_DIMPACT_LOGO,
        height_of_the_dimpact_logo,
    );
    if check_collision_frecs(frect_of_the_dimpact_logo, screen_rect) {
        draw_texture_ex(
            ui_sprites,
            DIMPACT_LOGO_ID,
            Vec2::new(frect_of_the_dimpact_logo.x, frect_of_the_dimpact_logo.y),
            SCALE_OF_THE_DIMPACT_LOGO,
            NO_TINT_COLOR,
            logos,
            layer_size,
        );
    }

    draw_title_of_screen(
        ui_sprites,
        title,
        title_y,
        title_color,
        projection_size,
        fonts,
        layer_size,
    );

    let parade_walk = calculate_xs_of_parade(
        parade_tick,
        projection_size.x * (METER / PIXELS_PER_METER),
        player_size,
        enemy_size,
    );
    if let Some(parade_walk) = parade_walk {
        const PARADE_MARGIN_ABOVE_THE_FIRST_ITEM: f32 = 4.0;
        let mut bottom_of_the_parade =
            read_of_menu_choice_kind(&startup_look.menu_choices, MenuChoiceKind::StartGame)
                .place
                .y
                - PARADE_MARGIN_ABOVE_THE_FIRST_ITEM;
        if parade_walk.walks_to_the_right {
            const PARADE_MARGIN_ABOVE_THE_TITLE: f32 = 4.0;
            bottom_of_the_parade = title_y - PARADE_MARGIN_ABOVE_THE_TITLE;
        }
        let mut progress_of_the_animation = calculate_progress_of_animation(
            parade_tick.rem_euclid(animation_ticks),
            animation_ticks,
        );
        let mut parade_walk_of_the_previous_tick = None;
        if let Some(parade_tick_previous) = parade_tick_of_the_previous_tick {
            let parade_walk_previous = calculate_xs_of_parade(
                parade_tick_previous,
                projection_size.x * (METER / PIXELS_PER_METER),
                player_size,
                enemy_size,
            );
            if let Some(parade_walk_previous) = parade_walk_previous
                && parade_walk_previous.walks_to_the_right == parade_walk.walks_to_the_right
            {
                parade_walk_of_the_previous_tick = Some(parade_walk_previous);
            }

            progress_of_the_animation = calculate_lerp(
                calculate_progress_of_animation(
                    parade_tick_previous.rem_euclid(animation_ticks),
                    animation_ticks,
                ),
                progress_of_the_animation,
                alpha,
            );
        }

        let unit_of_the_world = (METER / PIXELS_PER_METER) as f32;
        for (index, walker) in parade_walk.walkers.iter().enumerate() {
            let mut x_of_the_walker = walker.x as f32;
            if let Some(walker_of_the_previous_tick) = parade_walk_of_the_previous_tick
                .as_ref()
                .and_then(|parade_walk_previous| parade_walk_previous.walkers.get(index))
            {
                x_of_the_walker =
                    calculate_lerp(walker_of_the_previous_tick.x as f32, x_of_the_walker, alpha);
            }

            let corner_of_the_walker = Vec2::new(
                x_of_the_walker,
                ((bottom_of_the_parade as i32) * (METER / PIXELS_PER_METER) - walker.size) as f32,
            );
            let frect_of_the_walker = FRect::new(
                corner_of_the_walker.x / unit_of_the_world,
                corner_of_the_walker.y / unit_of_the_world,
                walker.size as f32 / unit_of_the_world,
                walker.size as f32 / unit_of_the_world,
            );
            match walker.kind {
                ParadeWalkerKind::Enemy(enemy_kind) => {
                    let atlas_sprite = *read_of_enemy_kind(&ENEMY_ATLAS_SPRITES, enemy_kind);
                    let destination = calculate_frect_of_beating_collider(
                        frect_of_the_walker,
                        progress_of_the_animation,
                    );
                    if !check_collision_frecs(destination, screen_rect) {
                        continue;
                    }

                    draw_texture_dest(
                        ui_sprites,
                        ATLAS_INDEX,
                        layer_size,
                        frame_of_sprite(atlas_sprite),
                        destination,
                        ENEMY_COLOR,
                    );
                }
                ParadeWalkerKind::Player => {
                    if !check_collision_frecs(frect_of_the_walker, screen_rect) {
                        continue;
                    }

                    draw_texture_pro(
                        ui_sprites,
                        ATLAS_INDEX,
                        layer_size,
                        frame_of_sprite(PLAYER_ATLAS_SPRITE),
                        FRect::new(
                            frect_of_the_walker.x + frect_of_the_walker.w / 2.0,
                            frect_of_the_walker.y + frect_of_the_walker.h / 2.0,
                            frect_of_the_walker.w,
                            frect_of_the_walker.h,
                        ),
                        Vec2::new(frect_of_the_walker.w / 2.0, frect_of_the_walker.h / 2.0),
                        calculate_tilt_of_walking_player(corner_of_the_walker),
                        PLAYER_COLOR,
                    );
                }
            }
        }
    }

    for menu_choice_kind in MENU_CHOICE_KINDS {
        let color = if menu_choice_kind == menu_choice {
            marked_color
        } else {
            unmarked_color
        };

        let item_of_the_menu =
            read_of_menu_choice_kind(&startup_look.menu_choices, menu_choice_kind);
        draw_text_ex(
            ui_sprites,
            TEXT_FONT_ID,
            item_of_the_menu.text,
            Vec2::new(item_of_the_menu.place.x, item_of_the_menu.place.y),
            fonts
                .get(TEXT_FONT_ID.0)
                .map_or(0.0, |font| font.description.size),
            color,
            fonts,
            layer_size,
        );
    }
}

/// Draws the frame of the startup scene: uploads the sprites of the interface and draws them into
/// the final frame texture, which it clears first, then the debug interface.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the GPU, the surface and the debug interface wgpu and egui need"
)]
pub(crate) fn scene_startup_render_frame(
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

/// Runs a tick of the startup scene: moves the parade on, and marks and chooses the menu items
/// with the keys and the pointer.
///
/// Returns the marked menu item and whether it is chosen.
#[must_use]
pub(crate) fn scene_startup_update(
    parade_tick: &mut i32,
    commands: &VecDeque<InputCommand>,
    menu_choice: MenuChoiceKind,
) -> SceneStartupResult {
    *parade_tick += 1;
    let mut index = calculate_index_of_menu_choice(menu_choice);
    let mut hovered = false;
    let mut selected_requested = false;
    let mut index_selected = index;
    for command in commands {
        #[expect(
            clippy::wildcard_enum_match_arm,
            reason = "as the partial switch of the Odin code, the other commands do not point at the menu"
        )]
        match command {
            InputCommand::SceneStartupStartGameChoicePointed => {
                index = calculate_index_of_menu_choice(MenuChoiceKind::StartGame);
                hovered = true;
            }
            InputCommand::SceneStartupStartGameChoiceSelected => {
                index_selected = calculate_index_of_menu_choice(MenuChoiceKind::StartGame);
                hovered = true;
                selected_requested = true;
            }
            InputCommand::SceneStartupQuitGameChoicePointed => {
                index = calculate_index_of_menu_choice(MenuChoiceKind::QuitGame);
                hovered = true;
            }
            InputCommand::SceneStartupQuitGameChoiceSelected => {
                index_selected = calculate_index_of_menu_choice(MenuChoiceKind::QuitGame);
                hovered = true;
                selected_requested = true;
            }
            _ => {}
        }
    }

    let mut choose_requested = false;
    for command in commands {
        #[expect(
            clippy::wildcard_enum_match_arm,
            reason = "as the partial switch of the Odin code, the other commands do not move the menu"
        )]
        match command {
            InputCommand::KeySelectUp => {
                if !hovered && !choose_requested {
                    index = (index + MENU_CHOICE_KIND_COUNT - 1) % MENU_CHOICE_KIND_COUNT;
                }
            }
            InputCommand::KeySelectDown => {
                if !hovered && !choose_requested {
                    index = (index + 1) % MENU_CHOICE_KIND_COUNT;
                }
            }
            InputCommand::KeyChoose => choose_requested = true,
            _ => {}
        }
    }

    if selected_requested {
        index = index_selected;
    }

    SceneStartupResult::new(
        MENU_CHOICE_KINDS
            .get(index)
            .copied()
            .unwrap_or(MenuChoiceKind::StartGame),
        choose_requested || selected_requested,
    )
}

/// Eases a progress between 0 and 1 in and out with a quadratic curve, `easeInOutQuad` on
/// easings.net, as `ease.quadratic_in_out` of the Odin code computes it: in f64, with the second
/// half written as `-2p² + 4p - 1`, and rounded to f32 at the end.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "the Odin procedure computes an f32 progress in f64 and rounds the result to f32"
)]
#[expect(
    clippy::suboptimal_flops,
    reason = "the Odin procedure rounds every product and sum one by one"
)]
pub(crate) fn calculate_ease_in_out_quad(progress: f32) -> f32 {
    let progress = f64::from(progress);
    if progress < 0.5 {
        return (2.0 * progress * progress) as f32;
    }

    ((-2.0 * progress * progress) + (4.0 * progress) - 1.0) as f32
}

#[cfg(test)]
#[path = "scene_startup_integration_tests.rs"]
mod integration_tests;

#[cfg(test)]
#[path = "scene_startup_scene_tests.rs"]
mod scene_tests;

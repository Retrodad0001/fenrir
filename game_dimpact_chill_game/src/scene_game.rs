//! The game scene: the world of a level with the player, the enemies, the bombs, the walls, the
//! door and the pickups, how a tick moves it, and how it is drawn.

use std::collections::VecDeque;
use std::f32::consts::TAU;

use fenrir_utils::ai::{
    calculate_count_cells_grid, find_path_world_coordinates_a_star, get_cell_index,
    get_world_coordinate_grid_cell_center, is_target_cell_within_range,
};
use fenrir_utils::graphics::{Gpu, NO_TINT_COLOR, upload_to_instance_buffer};
use fenrir_utils::math::{
    FIXED_POINT_ONE, METER, calculate_cell_under_collider, calculate_center_collider,
    calculate_distance_per_tick, calculate_screen_rect_in_world, convert_irect_to_frect,
};
use fenrir_utils::physics::{
    TICKS_PER_SECOND, check_collision_frecs, check_collision_point_rec, check_collision_recs,
};
use fenrir_utils::random::{DefaultRandomState, get_random_i32_between, int_max};
use fenrir_utils::types::{Camera2D, FColor, FRect, IRect};
use glam::{IVec2, Mat4, Vec2, Vec3};
use winit::window::Window;

use crate::DebugInfo;
use crate::atlas_generated::AtlasSpriteKind;
use crate::atlas_sprites_generated::frame_of_sprite;
use crate::core_entities::{
    Bomb, Door, ENEMY_KIND_COUNT, ENEMY_KINDS, Enemy, EnemyKind, EnemyStateKind, Explosion,
    PICKUP_KIND_COUNT, PICKUP_KINDS, Particle, Pickup, PickupKind, Player, Wall,
    create_enemy_in_cell, create_player_in_cell, read_of_enemy_kind,
};
use crate::core_game_info::{GameInfo, LevelOutcomeKind, MusicRequestKind, PauseKind};
use crate::core_game_settings::GameSettings;
use crate::core_graphics::{
    Font, Logo, NPatchInfo, PostPipeline, PreviousTickOfGame, QuitChoice, Renderer, SpritePipeline,
    SurfaceOfWindow, read_layer_size_of_atlases,
};
use crate::core_input::InputCommand;
use crate::core_rendering::{
    ATLAS_INDEX, DIMPACT_LOGO_ID, ENEMY_ATLAS_SPRITES, ENEMY_COLOR, FONT_COUNT, HUD_FONT_ID,
    LOGO_MAX, LoadOpKind, PIXELS_PER_METER, PLAYER_ATLAS_SPRITE, PLAYER_COLOR, TEXT_FONT_ID,
    begin_frame, calculate_frect_of_beating_collider, calculate_place_between_ticks,
    calculate_place_of_button_of_end_screen, calculate_place_on_texels_of_font,
    calculate_places_of_buttons_of_quit_question, calculate_progress_of_animation,
    calculate_size_of_text, calculate_tilt_of_walking_player, calculate_view_projection,
    draw_debug_interface_pass, draw_end_screen, draw_message_in_middle_of_view, draw_overlay_pass,
    draw_post_pass, draw_text_ex, draw_text_with_an_outline, draw_texture_dest, draw_texture_ex,
    draw_texture_n_patch, draw_texture_pro, draw_texture_rec, draw_ui_pass, draw_world_pass,
    end_frame,
};
use crate::core_scenes::SceneKind;
use crate::scenes::{read_world_state_of_game, switch_world_to_scene_of_game};
use crate::shaders::{ShaderShakeVertex, ShaderSpriteVertex};
use crate::view::CAMERA_ZOOM_OF_THE_SCREEN;
use crate::world_constants::{LEVEL_MAX, TILE_SIZE};
use crate::{
    MenuChoiceKind, QUIT_CHOICE_KIND_COUNT, QUIT_CHOICE_KINDS, QuitChoiceKind, SOUND_KIND_COUNT,
    SoundKind, add_sound_to_play, read_of_quit_choice_kind,
};

/// How many arms a blast has: up, down, left and right.
pub(crate) const BLAST_ARM_COUNT: usize = 4;
/// The most bombs the world holds.
pub(crate) const BOMB_MAX: usize = 8;
/// The most enemies a level starts with in its corners.
pub(crate) const ENEMIES_PER_LEVEL_MAX: usize = 2;
/// The most enemies the world holds.
pub(crate) const ENEMY_MAX: usize = 40;
/// The most explosions the world holds.
pub(crate) const EXPLOSION_MAX: usize = BOMB_MAX;
/// How many cells a level grows by from one level to the next.
pub(crate) const LEVEL_GROWTH_CELLS: i32 = 4;
/// The size of the first level in cells.
pub(crate) const LEVEL_SIZE_AT_THE_START: IVec2 = IVec2::new(13, 9);
/// The most columns a level has.
pub(crate) const LEVEL_COLUMN_MAX: i32 =
    LEVEL_SIZE_AT_THE_START.x + LEVEL_GROWTH_CELLS * (LEVEL_MAX - 1);
/// The most rows a level has.
pub(crate) const LEVEL_ROW_MAX: i32 =
    LEVEL_SIZE_AT_THE_START.y + LEVEL_GROWTH_CELLS * (LEVEL_MAX - 1);
/// The most cells a level has.
pub(crate) const LEVEL_CELL_MAX: usize =
    LEVEL_COLUMN_MAX.unsigned_abs() as usize * LEVEL_ROW_MAX.unsigned_abs() as usize;
/// The most lives the player has.
pub(crate) const LIVES_MAX: i32 = 4;
/// One whole turn of the angle of a particle.
pub(crate) const PARTICLE_ANGLE_UNIT: i32 = 1024;
/// The length of the direction of a particle.
pub(crate) const PARTICLE_DIRECTION_UNIT: i32 = FIXED_POINT_ONE;
/// The most particles the world holds.
pub(crate) const PARTICLE_MAX: usize = 64;
/// The most cells the path of an enemy holds.
pub(crate) const PATH_MAX: usize = 256;
/// The cell the player starts on.
pub(crate) const START_CELL_OF_THE_PLAYER: IVec2 = IVec2::new(1, 1);
/// The most destructible walls a level holds.
pub(crate) const WALL_DESTRUCTIBLE_MAX: usize = LEVEL_CELL_MAX;

/// The state of the game scene.
#[derive(Debug, Default)]
pub(crate) struct SceneGameState {
    /// The world of the level.
    pub(crate) world_state: SceneGameSimulationState,
}

/// The world of a level.
#[derive(Debug)]
pub(crate) struct SceneGameSimulationState {
    /// The player.
    pub(crate) player: Player,
    /// The enemies.
    pub(crate) enemies: Vec<Enemy>,
    /// How many enemies are used.
    pub(crate) enemy_count: usize,
    /// The bombs.
    pub(crate) bombs: Vec<Bomb>,
    /// How many bombs are used.
    pub(crate) bomb_count: usize,
    /// The explosions.
    pub(crate) explosions: Vec<Explosion>,
    /// How many explosions are used.
    pub(crate) explosion_count: usize,
    /// The particles.
    pub(crate) particles: Vec<Particle>,
    /// How many particles are used.
    pub(crate) particle_count: usize,
    /// The walls, the door, the pickups and the generator of the level.
    pub(crate) level_grid: LevelGrid,
    /// How many enemies are alive.
    pub(crate) enemies_alive: i32,
    /// The ticks the level has run.
    pub(crate) ticks_of_the_level: i32,
    /// What happened in the last tick.
    pub(crate) events: Vec<SceneGameEvent>,
}

impl Default for SceneGameSimulationState {
    fn default() -> Self {
        Self {
            player: Player::default(),
            enemies: vec![Enemy::default(); ENEMY_MAX],
            enemy_count: 0,
            bombs: vec![Bomb::default(); BOMB_MAX],
            bomb_count: 0,
            explosions: vec![Explosion::default(); EXPLOSION_MAX],
            explosion_count: 0,
            particles: vec![Particle::default(); PARTICLE_MAX],
            particle_count: 0,
            level_grid: LevelGrid::default(),
            enemies_alive: 0,
            ticks_of_the_level: 0,
            events: Vec::new(),
        }
    }
}

/// The look of the game scene: the HUD, the color of a hit enemy and the texts of the buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct SceneGameLook {
    /// The height of the HUD.
    pub(crate) hud_height: f32,
    /// The color of an enemy that took a hit.
    pub(crate) enemy_hit_color: FColor,
    /// The text of the next level button.
    pub(crate) next_level_button_text: &'static str,
    /// The text of the restart button.
    pub(crate) restart_button_text: &'static str,
}

impl SceneGameLook {
    /// Creates the look of the game scene.
    ///
    /// # Panics
    ///
    /// Panics when the height of the HUD is negative.
    #[must_use]
    pub(crate) fn new(
        hud_height: f32,
        enemy_hit_color: FColor,
        next_level_button_text: &'static str,
        restart_button_text: &'static str,
    ) -> Self {
        assert!(
            hud_height >= 0.0,
            "the height of the HUD is {hud_height}, which is negative"
        );

        Self {
            hud_height,
            enemy_hit_color,
            next_level_button_text,
            restart_button_text,
        }
    }
}

/// What a tick of the game scene asks of the game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SceneGameResult {
    /// The sounds that play after the tick.
    pub(crate) sounds_to_play: [bool; SOUND_KIND_COUNT],
    /// Whether the music stops.
    pub(crate) music_stops: bool,
    /// What the scene asks for.
    pub(crate) request: SceneGameRequestKind,
}

impl SceneGameResult {
    /// Creates the result of a tick.
    #[must_use]
    pub(crate) const fn new(
        sounds_to_play: [bool; SOUND_KIND_COUNT],
        music_stops: bool,
        request: SceneGameRequestKind,
    ) -> Self {
        Self {
            sounds_to_play,
            music_stops,
            request,
        }
    }
}

/// What the game scene asks for after a tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SceneGameRequestKind {
    /// Nothing.
    #[default]
    None,
    /// The next level.
    NextLevel,
    /// The level the game starts at, with a new player.
    Restart,
    /// The game won scene.
    GameWon,
}

/// Something that happened in a tick of the game scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SceneGameEvent {
    /// A bat died.
    BatDied(EventBatDied),
    /// A bomb exploded.
    BombExploded(EventBombExploded),
    /// A necromancer died.
    NecromancerDied(EventNecromancerDied),
    /// The player lost a life.
    PlayerDied(EventPlayerDied),
    /// The player has no lives left.
    PlayerIsOutOfLives(EventPlayerIsOutOfLives),
    /// The player reached the door.
    PlayerReachedTheDoor(EventPlayerReachedTheDoor),
    /// The player took a pickup.
    PlayerTookAPickup(EventPlayerTookAPickup),
    /// The player took a step to the next cell.
    PlayerTookAStep(EventPlayerTookAStep),
    /// A skeleton died.
    SkeletonDied(EventSkeletonDied),
    /// A slime died.
    SlimeDied(EventSlimeDied),
}

/// A bat died.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EventBatDied;

/// A bomb exploded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EventBombExploded;

/// A necromancer died.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EventNecromancerDied;

/// The player lost a life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EventPlayerDied;

/// The player has no lives left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EventPlayerIsOutOfLives;

/// The player reached the door.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EventPlayerReachedTheDoor;

/// The player took a pickup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EventPlayerTookAPickup;

/// The player took a step to the next cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EventPlayerTookAStep;

/// A skeleton died.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EventSkeletonDied;

/// A slime died.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EventSlimeDied;

/// The walls, the door, the pickups and the generator of a level.
#[derive(Debug)]
pub(crate) struct LevelGrid {
    /// The size of the level in cells.
    pub(crate) level_size: IVec2,
    /// The cells of the solid walls.
    pub(crate) walls_solid: Vec<IVec2>,
    /// How many solid walls are used.
    pub(crate) wall_solid_count: usize,
    /// The destructible walls.
    pub(crate) walls_destructible: Vec<Wall>,
    /// How many destructible walls are used.
    pub(crate) wall_destructible_count: usize,
    /// The door.
    pub(crate) door: Door,
    /// The pickups.
    pub(crate) pickups: Vec<Pickup>,
    /// How many pickups are used.
    pub(crate) pickup_count: usize,
    /// The generator of the random numbers of the level.
    pub(crate) random_state: DefaultRandomState,
}

impl Default for LevelGrid {
    fn default() -> Self {
        /// The most pickups a level holds.
        const PICKUP_MAX: usize = 3;
        /// The most solid walls a level holds.
        const WALL_SOLID_MAX: usize = LEVEL_CELL_MAX;
        Self {
            level_size: IVec2::ZERO,
            walls_solid: vec![IVec2::ZERO; WALL_SOLID_MAX],
            wall_solid_count: 0,
            walls_destructible: vec![Wall::default(); WALL_DESTRUCTIBLE_MAX],
            wall_destructible_count: 0,
            door: Door::default(),
            pickups: vec![Pickup::default(); PICKUP_MAX],
            pickup_count: 0,
            random_state: DefaultRandomState::new(0),
        }
    }
}

/// What blocks a cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum CellBlockingKind {
    /// Nothing.
    #[default]
    Free,
    /// A solid wall.
    Solid,
    /// A destructible wall.
    Destructible,
}

/// What blocks a cell of the level and whether it can be walked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct LevelCell {
    /// What blocks the cell.
    pub(crate) blocking: CellBlockingKind,
    /// Whether the cell can be walked.
    pub(crate) walkable: bool,
}

/// The lives and the bomb limit the player starts a level with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PlayerStart {
    /// The lives.
    pub(crate) lives: i32,
    /// How many bombs the player lights at a time.
    pub(crate) bomb_limit: i32,
}

impl PlayerStart {
    /// Creates the start of the player.
    ///
    /// # Panics
    ///
    /// Panics when the lives or the bomb limit are negative.
    #[must_use]
    pub(crate) fn new(lives: i32, bomb_limit: i32) -> Self {
        assert!(
            lives >= 0 && bomb_limit >= 0,
            "the lives {lives} and the bomb limit {bomb_limit} of the player start are not both 0 or more"
        );

        Self { lives, bomb_limit }
    }
}

/// Returns the value of a pickup kind in an array with a value per pickup kind.
#[must_use]
pub(crate) const fn read_of_pickup_kind<T>(
    values: &[T; PICKUP_KIND_COUNT],
    pickup_kind: PickupKind,
) -> &T {
    match pickup_kind {
        PickupKind::Bomb => &values[0],
        PickupKind::Life => &values[1],
    }
}

/// Returns the lengths of the arms of the blast of a bomb: each arm reaches up to the blast
/// tiles, stops before a solid wall and stops on a destructible wall.
#[must_use]
pub(crate) fn calculate_arms_of_blast(
    cell_of_the_bomb: IVec2,
    blast_tiles: i32,
    cells: &[LevelCell],
    level_size: IVec2,
) -> [i32; BLAST_ARM_COUNT] {
    let mut result = [0; BLAST_ARM_COUNT];
    for (arm_index, arm) in result.iter_mut().enumerate() {
        for length in 1..=blast_tiles {
            let cell_of_the_arm = calculate_cell_of_arm(cell_of_the_bomb, arm_index, length);
            let Some(index_of_the_cell) = get_cell_index(cell_of_the_arm, level_size) else {
                break;
            };

            let Some(blocking_kind) = cells.get(index_of_the_cell).map(|cell| cell.blocking) else {
                break;
            };
            if blocking_kind == CellBlockingKind::Solid {
                break;
            }

            *arm = length;
            if blocking_kind == CellBlockingKind::Destructible {
                break;
            }
        }
    }

    result
}

/// Works out what blocks every cell of a level and which cells can be walked: the pillars, the
/// solid walls and the standing destructible walls block, and a lit bomb cannot be walked.
pub(crate) fn calculate_blocking_and_walkable_cells_of_level(
    level_size: IVec2,
    walls_solid: &[IVec2],
    walls_destructible: &[Wall],
    bombs: &[Bomb],
    result_cells: &mut [LevelCell],
) {
    for row in 0..level_size.y {
        for column in 0..level_size.x {
            let Some(index_of_the_cell) = get_cell_index(IVec2::new(column, row), level_size)
            else {
                continue;
            };

            let blocking_kind = if is_cell_a_pillar(column, row, level_size) {
                CellBlockingKind::Solid
            } else {
                CellBlockingKind::Free
            };
            write_blocking_at(result_cells, index_of_the_cell, blocking_kind);
        }
    }

    for cell_of_the_wall in walls_solid {
        let index_of_the_cell = get_cell_index(*cell_of_the_wall, level_size).unwrap_or(0);
        write_blocking_at(result_cells, index_of_the_cell, CellBlockingKind::Solid);
    }

    for wall in walls_destructible {
        if !wall.standing {
            continue;
        }

        let index_of_the_cell = get_cell_index(wall.cell, level_size).unwrap_or(0);
        if read_at(result_cells, index_of_the_cell).blocking == CellBlockingKind::Solid {
            continue;
        }

        write_blocking_at(
            result_cells,
            index_of_the_cell,
            CellBlockingKind::Destructible,
        );
    }

    for cell in result_cells.iter_mut() {
        cell.walkable = cell.blocking == CellBlockingKind::Free;
    }

    for bomb in bombs {
        if !bomb.lit {
            continue;
        }

        let index_of_the_cell = get_cell_index(bomb.cell, level_size).unwrap_or(0);
        write_not_walkable_at(result_cells, index_of_the_cell);
    }
}

/// Returns the cell of an arm of a blast at a length from the bomb.
#[must_use]
pub(crate) fn calculate_cell_of_arm(
    cell_of_the_bomb: IVec2,
    arm_index: usize,
    length: i32,
) -> IVec2 {
    const BLAST_ARM_DIRECTIONS: [IVec2; BLAST_ARM_COUNT] = [
        IVec2::new(0, -1),
        IVec2::new(0, 1),
        IVec2::new(-1, 0),
        IVec2::new(1, 0),
    ];
    let direction = BLAST_ARM_DIRECTIONS
        .get(arm_index)
        .copied()
        .unwrap_or(IVec2::ZERO);

    cell_of_the_bomb + direction * length
}

/// Returns a collider moved one tick at a speed toward a place, and the velocity of the move.
#[must_use]
pub(crate) fn calculate_collider_moved_toward_place(
    collider: IRect,
    place: IVec2,
    speed_meter_per_sec: i32,
) -> (IRect, IVec2) {
    let distance_per_tick = calculate_distance_per_tick(speed_meter_per_sec);
    let away = place - IVec2::new(collider.x, collider.y);
    let movement = away
        .max(IVec2::new(-distance_per_tick, -distance_per_tick))
        .min(IVec2::new(distance_per_tick, distance_per_tick));

    let mut collider = collider;
    collider.x += movement.x;
    collider.y += movement.y;

    let velocity = movement.signum() * speed_meter_per_sec;

    (collider, velocity)
}

/// Returns the collider of a size on the center of a cell.
#[must_use]
pub(crate) fn calculate_collider_of_size_in_cell(cell: IVec2, size: i32, tile_size: i32) -> IRect {
    let center_of_the_cell = get_world_coordinate_grid_cell_center(
        IVec2::new(0, 0),
        cell,
        IVec2::new(tile_size, tile_size),
    );

    IRect::new(
        center_of_the_cell.x - size / 2,
        center_of_the_cell.y - size / 2,
        size,
        size,
    )
}

/// Returns how many bombs are lit, and the first bomb that is not lit.
#[must_use]
pub(crate) fn calculate_count_and_free_slot_of_lit_bombs(bombs: &[Bomb]) -> (i32, Option<usize>) {
    let mut lit_count = 0;
    let mut index_of_the_free_bomb = None;
    for (index, bomb) in bombs.iter().enumerate() {
        if bomb.lit {
            lit_count += 1;

            continue;
        }

        if index_of_the_free_bomb.is_none() {
            index_of_the_free_bomb = Some(index);
        }
    }

    (lit_count, index_of_the_free_bomb)
}

/// Returns the free cell nearest a corner: a cell with an odd column and an odd row.
#[must_use]
pub(crate) const fn calculate_free_cell_nearest_corner(corner: IVec2) -> IVec2 {
    let mut corner = corner;
    if corner.x % 2 == 0 {
        corner.x -= 1;
    }

    if corner.y % 2 == 0 {
        corner.y -= 1;
    }

    corner
}

/// Returns the corner of a collider of a size on the center of a cell.
#[must_use]
pub(crate) fn calculate_place_of_size_in_cell(cell: IVec2, size: i32, tile_size: i32) -> IVec2 {
    let collider_of_the_size_in_the_cell =
        calculate_collider_of_size_in_cell(cell, size, tile_size);

    IVec2::new(
        collider_of_the_size_in_the_cell.x,
        collider_of_the_size_in_the_cell.y,
    )
}

/// Returns the size of a level in cells: the first level grows by a random choice of the seed
/// for every level after it.
#[must_use]
pub(crate) fn calculate_size_of_level(level: i32, level_at_the_start: i32, seed: u64) -> IVec2 {
    let mut generator = DefaultRandomState::new(seed);
    let mut result = LEVEL_SIZE_AT_THE_START;
    for _ in level_at_the_start..level {
        const GROWTH_CHOICES: [IVec2; 3] = [
            IVec2::new(LEVEL_GROWTH_CELLS, 0),
            IVec2::new(0, LEVEL_GROWTH_CELLS),
            IVec2::new(LEVEL_GROWTH_CELLS / 2, LEVEL_GROWTH_CELLS / 2),
        ];
        let growth_choice = GROWTH_CHOICES
            .get(
                usize::try_from(int_max(
                    i64::try_from(GROWTH_CHOICES.len()).unwrap_or(1),
                    &mut generator,
                ))
                .unwrap_or(0),
            )
            .copied()
            .unwrap_or(IVec2::ZERO);
        result.x += growth_choice.x;
        result.y += growth_choice.y;
    }

    result
}

/// Returns the squared distance between the centers of two cells.
#[must_use]
pub(crate) fn calculate_squared_distance_between_cells(
    first: IVec2,
    second: IVec2,
    tile_size: i32,
) -> i64 {
    let center_of_the_first_cell = get_world_coordinate_grid_cell_center(
        IVec2::new(0, 0),
        first,
        IVec2::new(tile_size, tile_size),
    );
    let center_of_the_second_cell = get_world_coordinate_grid_cell_center(
        IVec2::new(0, 0),
        second,
        IVec2::new(tile_size, tile_size),
    );
    let difference = [
        i64::from(center_of_the_second_cell.x) - i64::from(center_of_the_first_cell.x),
        i64::from(center_of_the_second_cell.y) - i64::from(center_of_the_first_cell.y),
    ];

    difference[0] * difference[0] + difference[1] * difference[1]
}

/// Returns how many exploding bombs cover a cell with their blast: a bomb explodes when it is
/// lit and its fuse of the next tick has burnt.
#[must_use]
pub(crate) fn count_exploding_bombs_whose_blast_covers_cell(cell: IVec2, bombs: &[Bomb]) -> i32 {
    let mut result = 0;
    for bomb in bombs {
        if is_cell_in_cross_of_an_exploding_bomb(cell, std::slice::from_ref(bomb)) {
            result += 1;
        }
    }

    result
}

/// Picks one of the values that are a candidate with the generator.
///
/// Returns the index of the candidate, or `None` when there is no candidate.
#[must_use]
pub(crate) fn determine_candidate_based_on_generator<T>(
    values: &[T],
    is_candidate: impl Fn(&T) -> bool,
    generator: &mut DefaultRandomState,
) -> Option<usize> {
    let candidate_count = values.iter().filter(|value| is_candidate(value)).count();
    if candidate_count == 0 {
        return None;
    }

    let mut int_max = usize::try_from(int_max(
        i64::try_from(candidate_count).unwrap_or(1),
        generator,
    ))
    .unwrap_or(0);
    for (index, value) in values.iter().enumerate() {
        if !is_candidate(value) {
            continue;
        }

        if int_max > 0 {
            int_max -= 1;
            continue;
        }

        return Some(index);
    }

    None
}

/// Returns the cell of the step of the path an enemy walks to, or `None` when it stands or its
/// path is walked.
#[must_use]
pub(crate) fn determine_cell_based_on_path_step(
    state_kind: EnemyStateKind,
    path_step: usize,
    path_length: usize,
    path: &[IVec2],
) -> Option<IVec2> {
    if state_kind == EnemyStateKind::Idle || path_step >= path_length {
        return None;
    }

    path.get(path_step).copied()
}

/// Returns the cell under the player, or `None` when the player has no lives.
#[must_use]
pub(crate) fn determine_cell_based_on_player(
    collider: IRect,
    lives: i32,
    tile_size: i32,
) -> Option<IVec2> {
    if !is_player_with_lives(lives) {
        return None;
    }

    Some(calculate_cell_under_collider(collider, tile_size))
}

/// A cell of the level and whether a new thing can be put on it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct FreePlace {
    /// The cell.
    cell: IVec2,
    /// Whether the cell is free.
    free: bool,
}

/// Picks a free cell of the level with its generator: a walkable cell outside the square of the
/// start, without a bomb, an enemy or the door. Without such a cell, it takes the walkable cell
/// farthest from the start.
///
/// Returns the cell, or `None` when no cell can be walked.
#[must_use]
pub(crate) fn determine_free_cell_based_on_world(
    level_grid: &mut LevelGrid,
    bombs: &[Bomb],
    enemies: &[Enemy],
) -> Option<IVec2> {
    let count_of_the_cells_of_the_level = calculate_count_cells_grid(level_grid.level_size);
    let mut cells = vec![LevelCell::default(); count_of_the_cells_of_the_level];
    calculate_blocking_and_walkable_cells_of_level(
        level_grid.level_size,
        read_first(&level_grid.walls_solid, level_grid.wall_solid_count),
        read_first(
            &level_grid.walls_destructible,
            level_grid.wall_destructible_count,
        ),
        bombs,
        &mut cells,
    );
    for enemy in enemies {
        if let Some(index_of_the_cell) = get_cell_index(enemy.target_cell, level_grid.level_size) {
            write_not_walkable_at(&mut cells, index_of_the_cell);
        }
    }

    if let Some(index_of_the_cell_of_the_door) =
        get_cell_index(level_grid.door.cell, level_grid.level_size)
    {
        write_not_walkable_at(&mut cells, index_of_the_cell_of_the_door);
    }

    let mut places = vec![FreePlace::default(); count_of_the_cells_of_the_level];
    for row in 0..level_grid.level_size.y {
        for column in 0..level_grid.level_size.x {
            let cell = IVec2::new(column, row);
            let Some(index_of_the_cell) = get_cell_index(cell, level_grid.level_size) else {
                continue;
            };

            write_at(
                &mut places,
                index_of_the_cell,
                FreePlace {
                    cell,
                    free: is_cell_walkable(cell, &cells, level_grid.level_size)
                        && !is_cell_in_square_of_start(cell),
                },
            );
        }
    }

    let Some(one_of_the_candidates) = determine_candidate_based_on_generator(
        &places,
        |place| place.free,
        &mut level_grid.random_state,
    ) else {
        let mut cell_farthest = IVec2::ZERO;
        let mut squared_distance_of_the_cell_farthest: i64 = 0;
        let mut a_free_cell_is_found = false;
        for row in 0..level_grid.level_size.y {
            for column in 0..level_grid.level_size.x {
                let cell_in_the_level = IVec2::new(column, row);
                if !is_cell_walkable(cell_in_the_level, &cells, level_grid.level_size) {
                    continue;
                }

                let squared_distance_to_the_start = calculate_squared_distance_between_cells(
                    cell_in_the_level,
                    START_CELL_OF_THE_PLAYER,
                    TILE_SIZE,
                );
                if a_free_cell_is_found
                    && squared_distance_to_the_start <= squared_distance_of_the_cell_farthest
                {
                    continue;
                }

                cell_farthest = cell_in_the_level;
                squared_distance_of_the_cell_farthest = squared_distance_to_the_start;
                a_free_cell_is_found = true;
            }
        }

        if !a_free_cell_is_found {
            return None;
        }

        return Some(cell_farthest);
    };

    places.get(one_of_the_candidates).map(|place| place.cell)
}

/// Returns the index of the first enemy that is not alive, or the index after the used enemies.
///
/// Returns `None` when every enemy is alive and the enemies are full.
#[must_use]
pub(crate) fn determine_free_enemy_index_based_on_alive(
    enemies: &[Enemy],
    enemy_count: usize,
) -> Option<usize> {
    if let Some(index) = enemies.iter().position(|enemy| !enemy.alive) {
        return Some(index);
    }

    if enemy_count >= ENEMY_MAX {
        return None;
    }

    Some(enemy_count)
}

/// Writes the enemies left, the lives left and the bomb limit of the world to the game.
pub(crate) const fn determine_progress_based_on_world(
    game: &mut GameInfo<'_>,
    enemies_alive: i32,
    lives: i32,
    bomb_limit: i32,
) {
    game.enemies_left = enemies_alive;
    game.lives_left = lives;
    game.bomb_limit = bomb_limit;
}

/// Finds the shortest path between two cells over the walkable cells, and writes its cells
/// after the start into the result path.
///
/// Returns how many cells the path holds, or `None` when no path is found or it does not fit.
#[must_use]
pub(crate) fn find_path_between_cells(
    start: IVec2,
    goal: IVec2,
    grid_size: IVec2,
    cells: &[LevelCell],
    result_path: &mut [IVec2],
) -> Option<usize> {
    const ONE_WORLD_UNIT_PER_CELL: i32 = 1;
    let world_coordinates_of_the_path = find_path_world_coordinates_a_star(
        IVec2::new(0, 0),
        grid_size,
        IVec2::new(ONE_WORLD_UNIT_PER_CELL, ONE_WORLD_UNIT_PER_CELL),
        start,
        goal,
        |index_of_the_cell| {
            cells
                .get(index_of_the_cell)
                .is_some_and(|cell| cell.walkable)
        },
    )?;
    if world_coordinates_of_the_path.len() > result_path.len() {
        return None;
    }

    for (cell, world_coordinate) in result_path.iter_mut().zip(&world_coordinates_of_the_path) {
        *cell = *world_coordinate;
    }

    Some(world_coordinates_of_the_path.len())
}

/// Returns whether a bomb explodes: it is lit and its fuse has burnt.
#[must_use]
pub(crate) const fn is_bomb_exploding(lit: bool, fuse_tick: i32) -> bool {
    lit && fuse_tick <= 0
}

/// Returns whether a cell is a pillar: a cell of the border of the level, or a cell with an even
/// column and an even row.
#[must_use]
pub(crate) fn is_cell_a_pillar(column: i32, row: i32, level_size: IVec2) -> bool {
    let irect = IRect::new(1, 1, level_size.x - 2, level_size.y - 2);
    if !check_collision_point_rec(IVec2::new(column, row), irect) {
        return true;
    }

    column % 2 == 0 && row % 2 == 0
}

/// Returns whether a cell lies in the cross of the blast of one of the exploding bombs: a bomb
/// explodes when it is lit and its fuse of the next tick has burnt.
#[must_use]
pub(crate) fn is_cell_in_cross_of_an_exploding_bomb(cell: IVec2, bombs: &[Bomb]) -> bool {
    for bomb in bombs {
        if !is_bomb_exploding(bomb.lit, bomb.fuse_tick_next) {
            continue;
        }

        let [arm_up, arm_down, arm_left, arm_right] = bomb.blast_arms;

        const ARM_UP: usize = 0;
        let end_of_the_arm_up = calculate_cell_of_arm(bomb.cell, ARM_UP, arm_up);

        const ARM_LEFT: usize = 2;
        let end_of_the_arm_left = calculate_cell_of_arm(bomb.cell, ARM_LEFT, arm_left);
        let vertical_beam = IRect::new(
            end_of_the_arm_up.x,
            end_of_the_arm_up.y,
            1,
            arm_up + 1 + arm_down,
        );
        let horizontal_beam = IRect::new(
            end_of_the_arm_left.x,
            end_of_the_arm_left.y,
            arm_left + 1 + arm_right,
            1,
        );
        if check_collision_point_rec(cell, vertical_beam)
            || check_collision_point_rec(cell, horizontal_beam)
        {
            return true;
        }
    }

    false
}

/// Returns whether a cell lies in the square of the start, where the door is never hidden.
#[must_use]
pub(crate) fn is_cell_in_square_of_start(cell: IVec2) -> bool {
    const DOOR_CLEARING_CELLS: i32 = 9;
    let irect = IRect::new(
        START_CELL_OF_THE_PLAYER.x,
        START_CELL_OF_THE_PLAYER.y,
        DOOR_CLEARING_CELLS + 1,
        DOOR_CLEARING_CELLS + 1,
    );

    check_collision_point_rec(cell, irect)
}

/// Returns whether a cell lies in the level and can be walked.
#[must_use]
pub(crate) fn is_cell_walkable(cell: IVec2, cells: &[LevelCell], level_size: IVec2) -> bool {
    let Some(index_of_the_cell) = get_cell_index(cell, level_size) else {
        return false;
    };

    cells
        .get(index_of_the_cell)
        .is_some_and(|cell_of_the_level| cell_of_the_level.walkable)
}

/// Returns whether a cell lies within a range of one of the cells.
#[must_use]
pub(crate) fn is_cell_within_range_of_a_cell(cell: IVec2, cells: &[IVec2], range: usize) -> bool {
    cells
        .iter()
        .any(|other_cell| is_target_cell_within_range(cell, *other_cell, range))
}

/// Returns whether a collider stands on the place of its size on the center of a cell.
#[must_use]
pub(crate) fn is_collider_on_place_in_cell(
    collider: IRect,
    cell: IVec2,
    size: i32,
    tile_size: i32,
) -> bool {
    let place_of_the_size_in_the_cell = calculate_place_of_size_in_cell(cell, size, tile_size);

    IVec2::new(collider.x, collider.y) == place_of_the_size_in_the_cell
}

/// Returns whether the player has lives.
#[must_use]
pub(crate) const fn is_player_with_lives(lives: i32) -> bool {
    lives > 0
}

/// Returns whether the state of an enemy ends with this tick.
#[must_use]
pub(crate) const fn is_state_of_enemy_running_out(
    state_tick: i32,
    state_kind: EnemyStateKind,
    enemy_idle_ticks: i32,
    enemy_state_ticks: i32,
) -> bool {
    let ticks_of_the_state = match state_kind {
        EnemyStateKind::Idle => enemy_idle_ticks,
        EnemyStateKind::Moving => enemy_state_ticks,
    };

    state_tick + 1 >= ticks_of_the_state
}

/// Runs one tick of the world: the player walks, the enemies pick and walk their paths, the
/// bombs burn and explode, the blasts break walls and hit enemies and the player, the pickups
/// are taken, the explosions and the particles age, and the necromancers summon bats.
#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "the tick runs in one procedure, as in the Odin code"
)]
pub(crate) fn process_tick_scene_game(
    world_state: &mut SceneGameSimulationState,
    direction_of_the_player: IVec2,
    drop_bomb: bool,
    game_settings: GameSettings,
) {
    let blast_tiles: i32 = game_settings.blast_tiles;
    let bomb_fuse_ticks: i32 = game_settings.bomb_fuse_ticks;
    let bombs_lit_at_a_time: i32 = game_settings.bombs_lit_at_a_time;
    let enemy_hits_to_die: [i32; ENEMY_KIND_COUNT] = game_settings.enemy_hits_to_die;
    let enemy_idle_ticks: i32 = game_settings.enemy_idle_ticks;
    let enemy_size: i32 = game_settings.enemy_size;
    let enemy_state_ticks: i32 = game_settings.enemy_state_ticks;
    let explosion_ticks: i32 = game_settings.explosion_ticks;
    let necromancer_spawn_ticks: i32 = game_settings.necromancer_spawn_ticks;
    let particle_size_max: i32 = game_settings.particle_size_max;
    let particle_ticks_max: i32 = game_settings.particle_ticks_max;
    let particles_per_cell: i32 = game_settings.particles_per_cell;
    let path_window_cells: i32 = game_settings.path_window_cells;
    let player_size: i32 = game_settings.player_size;
    let tile_size: i32 = TILE_SIZE;
    let mut generator = std::mem::replace(
        &mut world_state.level_grid.random_state,
        DefaultRandomState::new(0),
    );

    let level_size: IVec2 = world_state.level_grid.level_size;
    let count_of_the_cells_of_the_level = calculate_count_cells_grid(level_size);
    let mut cells = vec![LevelCell::default(); count_of_the_cells_of_the_level];
    calculate_blocking_and_walkable_cells_of_level(
        level_size,
        read_first(
            &world_state.level_grid.walls_solid,
            world_state.level_grid.wall_solid_count,
        ),
        read_first(
            &world_state.level_grid.walls_destructible,
            world_state.level_grid.wall_destructible_count,
        ),
        read_first(&world_state.bombs, world_state.bomb_count),
        &mut cells,
    );
    if is_player_with_lives(world_state.player.lives) {
        let player = &mut world_state.player;
        player.direction = direction_of_the_player;
        let target_cell_before_the_choice = player.target_cell;

        let target_cell = player.target_cell;
        let center_of_the_cell =
            calculate_place_of_size_in_cell(target_cell, player_size, tile_size);
        let away = center_of_the_cell - IVec2::new(player.collider.x, player.collider.y);
        if away == IVec2::ZERO {
            let directions_of_the_keys = [
                IVec2::new(player.direction.x, 0),
                IVec2::new(0, player.direction.y),
            ];
            for direction in directions_of_the_keys {
                if direction == IVec2::ZERO {
                    continue;
                }

                let next_cell = target_cell + direction;
                if !is_cell_walkable(next_cell, &cells, level_size) {
                    continue;
                }

                player.target_cell = next_cell;
                break;
            }
        } else {
            let direction_of_the_move = away.signum();
            if player.direction.dot(direction_of_the_move) < 0 {
                player.target_cell = target_cell - direction_of_the_move;
            }
        }

        if player.target_cell != target_cell_before_the_choice {
            world_state
                .events
                .push(SceneGameEvent::PlayerTookAStep(EventPlayerTookAStep));
        }

        let center_of_the_target_cell =
            calculate_place_of_size_in_cell(player.target_cell, player_size, tile_size);
        (player.collider, player.velocity) = calculate_collider_moved_toward_place(
            player.collider,
            center_of_the_target_cell,
            player.max_speed,
        );
    }

    let enemy_count = world_state.enemy_count;
    for enemy in world_state.enemies.iter_mut().take(enemy_count) {
        let state_tick = enemy.state_tick;
        enemy.state_tick_next = state_tick;
        if !enemy.alive {
            continue;
        }

        enemy.state_tick_next = state_tick + 1;
        if is_state_of_enemy_running_out(
            state_tick,
            enemy.state_kind,
            enemy_idle_ticks,
            enemy_state_ticks,
        ) {
            enemy.state_tick_next = 0;
        }
    }

    for enemy in world_state.enemies.iter_mut().take(enemy_count) {
        let state_kind = enemy.state_kind;
        enemy.state_kind_next = state_kind;
        if !enemy.alive
            || !is_state_of_enemy_running_out(
                enemy.state_tick,
                state_kind,
                enemy_idle_ticks,
                enemy_state_ticks,
            )
        {
            continue;
        }

        let kind = enemy.kind;
        if kind == EnemyKind::Skeleton || kind == EnemyKind::Bat {
            enemy.state_kind_next = EnemyStateKind::Moving;
            continue;
        }

        enemy.state_kind_next = EnemyStateKind::Idle;
        if int_max(2, &mut generator) == 1 {
            enemy.state_kind_next = EnemyStateKind::Moving;
        }
    }

    let cell_of_the_player = determine_cell_based_on_player(
        world_state.player.collider,
        world_state.player.lives,
        TILE_SIZE,
    );

    let grid_size: IVec2 = world_state.level_grid.level_size;
    for enemy in world_state.enemies.iter_mut().take(enemy_count) {
        if !enemy.alive
            || !is_state_of_enemy_running_out(
                enemy.state_tick,
                enemy.state_kind,
                enemy_idle_ticks,
                enemy_state_ticks,
            )
        {
            continue;
        }

        enemy.path_length = 0;
        if enemy.state_kind_next != EnemyStateKind::Moving {
            continue;
        }

        let start = enemy.target_cell;
        let kind = enemy.kind;
        let result_path = &mut enemy.path;

        if kind == EnemyKind::Bat {
            let Some(cell_of_the_player) = cell_of_the_player else {
                continue;
            };

            if let Some(step_count) = find_path_between_cells(
                start,
                cell_of_the_player,
                grid_size,
                &cells,
                result_path.as_mut_slice(),
            ) && step_count > 0
            {
                enemy.path_length = step_count;
            }

            continue;
        }

        if kind == EnemyKind::Skeleton {
            let the_player_is_in_the_chase_range = cell_of_the_player.is_some_and(|cell| {
                const SKELETON_CHASE_RANGE_CELLS: usize = 10;
                is_target_cell_within_range(start, cell, SKELETON_CHASE_RANGE_CELLS)
            });
            if the_player_is_in_the_chase_range
                && let Some(cell_of_the_player) = cell_of_the_player
                && let Some(step_count) = find_path_between_cells(
                    start,
                    cell_of_the_player,
                    grid_size,
                    &cells,
                    result_path.as_mut_slice(),
                )
                && step_count > 0
            {
                enemy.path_length = step_count;
                continue;
            }
        }

        const GOAL_TRIES: i32 = 24;
        for _ in 0..GOAL_TRIES {
            let window = path_window_cells;
            let goal = IVec2::new(
                (start.x + get_random_i32_between(-window, window, &mut generator))
                    .clamp(0, grid_size.x - 1),
                (start.y + get_random_i32_between(-window, window, &mut generator))
                    .clamp(0, grid_size.y - 1),
            );
            let Some(step_count) =
                find_path_between_cells(start, goal, grid_size, &cells, result_path.as_mut_slice())
            else {
                continue;
            };
            if step_count == 0 {
                continue;
            }

            enemy.path_length = step_count;
            break;
        }
    }

    for enemy in world_state.enemies.iter_mut().take(enemy_count) {
        let state_kind_next = enemy.state_kind_next;
        enemy.state_kind_settled = state_kind_next;
        if !enemy.alive {
            continue;
        }

        if state_kind_next == EnemyStateKind::Moving && enemy.path_length == 0 {
            enemy.state_kind_settled = EnemyStateKind::Idle;
        }
    }

    for enemy in world_state.enemies.iter_mut().take(enemy_count) {
        let path_step = enemy.path_step;
        enemy.path_step_next = path_step;
        if !enemy.alive {
            continue;
        }

        if is_state_of_enemy_running_out(
            enemy.state_tick,
            enemy.state_kind,
            enemy_idle_ticks,
            enemy_state_ticks,
        ) {
            enemy.path_step_next = 0;

            continue;
        }

        let Some(cell_of_the_step) = determine_cell_based_on_path_step(
            enemy.state_kind_settled,
            path_step,
            enemy.path_length,
            &enemy.path,
        ) else {
            continue;
        };
        let target_cell = enemy.target_cell;
        if cell_of_the_step != target_cell {
            continue;
        }

        if !is_collider_on_place_in_cell(enemy.collider, target_cell, enemy_size, tile_size) {
            continue;
        }

        enemy.path_step_next = path_step + 1;
    }

    for enemy in world_state.enemies.iter_mut().take(enemy_count) {
        let target_cell = enemy.target_cell;
        enemy.target_cell_next = target_cell;
        if !enemy.alive {
            continue;
        }

        if !is_collider_on_place_in_cell(enemy.collider, target_cell, enemy_size, tile_size) {
            continue;
        }

        let Some(cell_of_the_step) = determine_cell_based_on_path_step(
            enemy.state_kind_settled,
            enemy.path_step_next,
            enemy.path_length,
            &enemy.path,
        ) else {
            continue;
        };
        if !is_cell_walkable(cell_of_the_step, &cells, level_size) {
            continue;
        }

        enemy.target_cell_next = cell_of_the_step;
    }

    for enemy in world_state.enemies.iter_mut().take(enemy_count) {
        let collider = enemy.collider;
        enemy.collider_moved = collider;
        enemy.velocity = IVec2::new(0, 0);
        if !enemy.alive {
            continue;
        }

        let center_of_the_cell =
            calculate_place_of_size_in_cell(enemy.target_cell_next, enemy_size, tile_size);
        (enemy.collider_moved, enemy.velocity) =
            calculate_collider_moved_toward_place(collider, center_of_the_cell, enemy.max_speed);
    }

    for enemy in world_state.enemies.iter_mut().take(world_state.enemy_count) {
        enemy.state_tick = enemy.state_tick_next;
        enemy.state_kind = enemy.state_kind_settled;
        enemy.path_step = enemy.path_step_next;
        enemy.target_cell = enemy.target_cell_next;
        enemy.collider = enemy.collider_moved;
    }

    let (count_and_the_free_slot_of_the_lit_bombs, index_of_the_free_bomb) =
        calculate_count_and_free_slot_of_lit_bombs(read_first(
            &world_state.bombs,
            world_state.bomb_count,
        ));
    let collider_of_the_bomb_dropper: IRect = world_state.player.collider;
    let lit_count: i32 = count_and_the_free_slot_of_the_lit_bombs;
    let bomb_limit: i32 = world_state.player.bomb_limit;

    let cell_under_the_player =
        calculate_cell_under_collider(collider_of_the_bomb_dropper, tile_size);
    let mut a_lit_bomb_is_on_the_cell = false;
    for bomb in world_state.bombs.iter().take(world_state.bomb_count) {
        if !bomb.lit {
            continue;
        }

        if bomb.cell == cell_under_the_player {
            a_lit_bomb_is_on_the_cell = true;
            break;
        }
    }

    if drop_bomb
        && is_player_with_lives(world_state.player.lives)
        && lit_count < bomb_limit
        && !a_lit_bomb_is_on_the_cell
    {
        let bomb = Bomb::new(cell_under_the_player, bomb_fuse_ticks, true);
        if let Some(index_of_a_free_bomb) = index_of_the_free_bomb {
            write_at(&mut world_state.bombs, index_of_a_free_bomb, bomb);
        } else if world_state.bomb_count < BOMB_MAX {
            write_at(&mut world_state.bombs, world_state.bomb_count, bomb);
            world_state.bomb_count += 1;
        }
    }

    let bomb_count = world_state.bomb_count;
    for bomb in world_state.bombs.iter_mut().take(bomb_count) {
        let fuse_tick = bomb.fuse_tick;
        bomb.fuse_tick_next = fuse_tick;
        if !bomb.lit {
            continue;
        }

        bomb.fuse_tick_next = (fuse_tick - 1).max(0);
    }

    for bomb in world_state.bombs.iter_mut().take(bomb_count) {
        let lit = bomb.lit;
        bomb.lit_next = lit && !is_bomb_exploding(lit, bomb.fuse_tick_next);
    }

    for bomb in world_state.bombs.iter_mut().take(bomb_count) {
        if !is_bomb_exploding(bomb.lit, bomb.fuse_tick_next) {
            continue;
        }

        bomb.blast_arms = calculate_arms_of_blast(bomb.cell, blast_tiles, &cells, level_size);
    }

    let bombs_of_the_tick: &[Bomb] = read_first(&world_state.bombs, bomb_count);

    for enemy in world_state.enemies.iter_mut().take(enemy_count) {
        let alive = enemy.alive;
        let hits_left = enemy.hits_left;
        enemy.alive_next = alive;
        enemy.hits_left_next = hits_left;
        if !alive {
            continue;
        }

        let exploding_bombs_whose_blast_covers_the_cell =
            count_exploding_bombs_whose_blast_covers_cell(
                calculate_cell_under_collider(enemy.collider, tile_size),
                bombs_of_the_tick,
            );
        let hits_left_next = (hits_left - exploding_bombs_whose_blast_covers_the_cell).max(0);
        enemy.hits_left_next = hits_left_next;
        enemy.alive_next = hits_left_next > 0;
    }

    for enemy in world_state.enemies.iter().take(enemy_count) {
        if !enemy.alive || enemy.alive_next {
            continue;
        }

        let event = match enemy.kind {
            EnemyKind::Slime => SceneGameEvent::SlimeDied(EventSlimeDied),
            EnemyKind::Skeleton => SceneGameEvent::SkeletonDied(EventSkeletonDied),
            EnemyKind::Necromancer => SceneGameEvent::NecromancerDied(EventNecromancerDied),
            EnemyKind::Bat => SceneGameEvent::BatDied(EventBatDied),
        };
        world_state.events.push(event);
    }

    let wall_destructible_count = world_state.level_grid.wall_destructible_count;
    for wall in world_state
        .level_grid
        .walls_destructible
        .iter_mut()
        .take(wall_destructible_count)
    {
        let standing = wall.standing;
        wall.standing_next = standing;
        if !standing {
            continue;
        }

        if is_cell_in_cross_of_an_exploding_bomb(wall.cell, bombs_of_the_tick) {
            wall.standing_next = false;
        }
    }

    let mut an_enemy_was_alive = false;
    let mut an_enemy_is_alive = false;
    for enemy in world_state.enemies.iter().take(enemy_count) {
        an_enemy_was_alive = an_enemy_was_alive || enemy.alive;
        an_enemy_is_alive = an_enemy_is_alive || enemy.alive_next;
    }

    let the_last_enemy_died = an_enemy_was_alive && !an_enemy_is_alive;
    if the_last_enemy_died {
        world_state.level_grid.door.visible = true;
    }

    let level_grid = &mut world_state.level_grid;
    for wall in level_grid
        .walls_destructible
        .iter_mut()
        .take(wall_destructible_count)
    {
        if wall.cell != level_grid.door.cell {
            continue;
        }

        if the_last_enemy_died {
            wall.standing_next = false;
        }

        if wall.standing && !wall.standing_next {
            level_grid.door.visible = true;
        }
    }

    let pickup_count_of_the_level = world_state.level_grid.pickup_count;
    let level_grid = &mut world_state.level_grid;
    for wall in level_grid
        .walls_destructible
        .iter()
        .take(wall_destructible_count)
    {
        if !wall.standing || wall.standing_next {
            continue;
        }

        for pickup in level_grid
            .pickups
            .iter_mut()
            .take(pickup_count_of_the_level)
        {
            if pickup.cell == wall.cell {
                pickup.visible = true;
            }
        }
    }

    for bomb in bombs_of_the_tick {
        if !is_bomb_exploding(bomb.lit, bomb.fuse_tick_next) {
            continue;
        }

        world_state
            .events
            .push(SceneGameEvent::BombExploded(EventBombExploded));
    }

    if is_player_with_lives(world_state.player.lives) {
        let collider_player: IRect = world_state.player.collider;

        let mut player_hits = count_exploding_bombs_whose_blast_covers_cell(
            calculate_cell_under_collider(collider_player, tile_size),
            bombs_of_the_tick,
        );

        for enemy in world_state.enemies.iter().take(enemy_count) {
            if !enemy.alive_next {
                continue;
            }

            if !check_collision_recs(enemy.collider, collider_player) {
                continue;
            }

            player_hits += 1;
        }

        let start_cell_of_the_player: IVec2 = START_CELL_OF_THE_PLAYER;
        let irect =
            calculate_collider_of_size_in_cell(start_cell_of_the_player, player_size, TILE_SIZE);
        let lives_before_the_hits = world_state.player.lives;
        let collider_at_the_start: IRect = irect;
        let cell_at_the_start = IVec2::new(start_cell_of_the_player.x, start_cell_of_the_player.y);
        let bomb_limit_at_the_start: i32 = bombs_lit_at_a_time;

        if player_hits > 0 {
            let result_player = &mut world_state.player;
            result_player.lives -= 1;
            result_player.bomb_limit = bomb_limit_at_the_start;
            result_player.collider = collider_at_the_start;
            result_player.target_cell = cell_at_the_start;
            result_player.velocity = IVec2::new(0, 0);
        }

        let lives: i32 = world_state.player.lives;
        if lives < lives_before_the_hits {
            world_state
                .events
                .push(SceneGameEvent::PlayerDied(EventPlayerDied));
        }

        let door: Door = world_state.level_grid.door;
        let collider_player_after_the_hits: IRect = world_state.player.collider;
        if door.visible
            && is_collider_on_place_in_cell(
                collider_player_after_the_hits,
                door.cell,
                player_size,
                tile_size,
            )
        {
            world_state
                .events
                .push(SceneGameEvent::PlayerReachedTheDoor(
                    EventPlayerReachedTheDoor,
                ));
        }

        let pickup_count_before_the_take = world_state.level_grid.pickup_count;
        let bomb_limit_max: i32 = i32::try_from(BOMB_MAX).unwrap_or(i32::MAX);
        let lives_max: i32 = LIVES_MAX;

        let mut count = 0;
        for index in 0..world_state.level_grid.pickup_count {
            let Some(pickup) = world_state.level_grid.pickups.get(index).copied() else {
                continue;
            };
            let result_player = &mut world_state.player;
            let taken = pickup.visible
                && is_collider_on_place_in_cell(
                    result_player.collider,
                    pickup.cell,
                    player_size,
                    tile_size,
                );
            if !taken {
                write_at(&mut world_state.level_grid.pickups, count, pickup);
                count += 1;
                continue;
            }

            match pickup.kind {
                PickupKind::Bomb => {
                    result_player.bomb_limit = (result_player.bomb_limit + 1).min(bomb_limit_max);
                }
                PickupKind::Life => {
                    result_player.lives = (result_player.lives + 1).min(lives_max);
                }
            }
        }

        world_state.level_grid.pickup_count = count;
        let pickup_count: usize = world_state.level_grid.pickup_count;
        if pickup_count < pickup_count_before_the_take {
            world_state
                .events
                .push(SceneGameEvent::PlayerTookAPickup(EventPlayerTookAPickup));
        }
    }

    if !is_player_with_lives(world_state.player.lives) {
        world_state
            .events
            .push(SceneGameEvent::PlayerIsOutOfLives(EventPlayerIsOutOfLives));
    }

    let mut count = 0;
    for index in 0..world_state.explosion_count {
        let result_explosions = &mut world_state.explosions;
        let Some(mut explosion) = result_explosions.get(index).copied() else {
            continue;
        };
        let ticks_left = explosion.ticks_left - 1;
        if ticks_left <= 0 {
            continue;
        }

        explosion.ticks_left = ticks_left;
        write_at(result_explosions, count, explosion);
        count += 1;
    }

    world_state.explosion_count = count;

    for bomb in bombs_of_the_tick {
        if !is_bomb_exploding(bomb.lit, bomb.fuse_tick_next) {
            continue;
        }

        if world_state.explosion_count >= EXPLOSION_MAX {
            continue;
        }

        let explosion = Explosion::new(bomb.cell, bomb.blast_arms, explosion_ticks);
        write_at(
            &mut world_state.explosions,
            world_state.explosion_count,
            explosion,
        );
        world_state.explosion_count += 1;
    }

    count = 0;
    for index in 0..world_state.particle_count {
        let result_particles = &mut world_state.particles;
        let Some(mut particle) = result_particles.get(index).copied() else {
            continue;
        };
        particle.ticks_left -= 1;
        if particle.ticks_left <= 0 {
            continue;
        }

        let distance_per_tick = calculate_distance_per_tick(particle.current_speed);
        particle.place.x += particle.direction.x * distance_per_tick / PARTICLE_DIRECTION_UNIT;
        particle.place.y += particle.direction.y * distance_per_tick / PARTICLE_DIRECTION_UNIT;

        const PARTICLE_SLOWDOWN_DENOMINATOR: i32 = 256;
        const PARTICLE_SLOWDOWN_NUMERATOR: i32 = 225;
        particle.current_speed =
            particle.current_speed * PARTICLE_SLOWDOWN_NUMERATOR / PARTICLE_SLOWDOWN_DENOMINATOR;
        particle.angle = (particle.angle + particle.spin).rem_euclid(PARTICLE_ANGLE_UNIT);
        write_at(result_particles, count, particle);
        count += 1;
    }

    world_state.particle_count = count;

    for bomb in bombs_of_the_tick {
        if !is_bomb_exploding(bomb.lit, bomb.fuse_tick_next) {
            continue;
        }

        let cell_of_the_exploding_bomb = bomb.cell;
        throw_particles_in_cell(
            cell_of_the_exploding_bomb,
            particle_size_max,
            particle_ticks_max,
            particles_per_cell,
            tile_size,
            &mut generator,
            &mut world_state.particles,
            &mut world_state.particle_count,
        );
        for (arm_index, arm_length) in bomb.blast_arms.into_iter().enumerate() {
            for length in 1..=arm_length {
                throw_particles_in_cell(
                    calculate_cell_of_arm(cell_of_the_exploding_bomb, arm_index, length),
                    particle_size_max,
                    particle_ticks_max,
                    particles_per_cell,
                    tile_size,
                    &mut generator,
                    &mut world_state.particles,
                    &mut world_state.particle_count,
                );
            }
        }
    }

    for bomb in world_state.bombs.iter_mut().take(world_state.bomb_count) {
        bomb.fuse_tick = bomb.fuse_tick_next;
        bomb.lit = bomb.lit_next;
    }

    for enemy in world_state.enemies.iter_mut().take(world_state.enemy_count) {
        enemy.alive = enemy.alive_next;
        enemy.hits_left = enemy.hits_left_next;
    }

    for wall in world_state
        .level_grid
        .walls_destructible
        .iter_mut()
        .take(world_state.level_grid.wall_destructible_count)
    {
        wall.standing = wall.standing_next;
    }

    let enemy_count_at_the_start = world_state.enemy_count;
    for index in 0..enemy_count_at_the_start {
        let result_enemies = &mut world_state.enemies;
        let Some(necromancer) = result_enemies.get_mut(index) else {
            continue;
        };
        if !necromancer.alive || necromancer.kind != EnemyKind::Necromancer {
            continue;
        }

        necromancer.ticks_until_the_next_bat -= 1;
        if necromancer.ticks_until_the_next_bat > 0 {
            continue;
        }

        necromancer.ticks_until_the_next_bat = necromancer_spawn_ticks;
        let collider_of_the_necromancer = necromancer.collider;
        let Some(index_of_a_free_enemy) = determine_free_enemy_index_based_on_alive(
            read_first(result_enemies, world_state.enemy_count),
            world_state.enemy_count,
        ) else {
            continue;
        };

        let cell_of_the_necromancer =
            calculate_cell_under_collider(collider_of_the_necromancer, tile_size);
        let mut cell_of_the_bat = cell_of_the_necromancer;

        const NEIGHBOR_STEPS: [IVec2; 4] = [
            IVec2::new(1, 0),
            IVec2::new(-1, 0),
            IVec2::new(0, 1),
            IVec2::new(0, -1),
        ];
        for step in NEIGHBOR_STEPS {
            let cell_of_the_neighbor = cell_of_the_necromancer + step;
            if is_cell_walkable(cell_of_the_neighbor, &cells, level_size) {
                cell_of_the_bat = cell_of_the_neighbor;
                break;
            }
        }

        const BAT_SPEED_METERS_PER_SECOND: i32 = 16 * METER / 100;
        let enemy = create_enemy_in_cell(
            EnemyKind::Bat,
            cell_of_the_bat,
            enemy_size,
            BAT_SPEED_METERS_PER_SECOND,
            enemy_hits_to_die,
            necromancer_spawn_ticks,
            tile_size,
        );
        write_at(result_enemies, index_of_a_free_enemy, enemy);
        if index_of_a_free_enemy == world_state.enemy_count {
            world_state.enemy_count += 1;
        }
    }

    let mut enemies_alive: i32 = 0;
    for enemy in read_first(&world_state.enemies, world_state.enemy_count) {
        if enemy.alive {
            enemies_alive += 1;
        }
    }

    world_state.enemies_alive = enemies_alive;
    let animation_tick_max: i32 = game_settings.animation_ticks;
    for enemy in world_state.enemies.iter_mut().take(world_state.enemy_count) {
        let animation_tick = enemy.animation_tick;
        enemy.animation_tick_next = animation_tick;
        if !enemy.alive {
            continue;
        }

        enemy.animation_tick_next = (animation_tick + 1) % animation_tick_max;
    }

    for enemy in world_state.enemies.iter_mut().take(world_state.enemy_count) {
        enemy.animation_tick = enemy.animation_tick_next;
    }

    world_state.ticks_of_the_level += 1;
    world_state.level_grid.random_state = generator;
}

/// Puts a standing destructible wall on a cell.
pub(crate) fn put_a_destructible_wall_in_cell(
    walls_destructible: &mut [Wall],
    wall_destructible_count: &mut usize,
    column: i32,
    row: i32,
) {
    let wall = Wall::new(IVec2::new(column, row), true);
    if let Some(slot) = walls_destructible.get_mut(*wall_destructible_count) {
        *slot = wall;
        *wall_destructible_count += 1;
    }
}

/// Puts an enemy that stands idle on the center of a cell.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn put_an_enemy_in_cell(
    enemies: &mut [Enemy],
    enemy_count: &mut usize,
    enemy_kind: EnemyKind,
    cell: IVec2,
    enemy_hits_to_die: [i32; ENEMY_KIND_COUNT],
    enemy_max_speed_meters_per_second: i32,
    enemy_size: i32,
    necromancer_spawn_ticks: i32,
) {
    let enemy = create_enemy_in_cell(
        enemy_kind,
        cell,
        enemy_size,
        enemy_max_speed_meters_per_second,
        enemy_hits_to_die,
        necromancer_spawn_ticks,
        TILE_SIZE,
    );
    if let Some(slot) = enemies.get_mut(*enemy_count) {
        *slot = enemy;
        *enemy_count += 1;
    }
}

/// A sprite of the HUD: its sprite of the atlas, where it lies and its tint.
#[derive(Clone, Copy, Debug)]
struct IconOfHud {
    /// The sprite of the atlas.
    atlas_sprite: AtlasSpriteKind,
    /// Where the sprite lies.
    dest: FRect,
    /// The tint of the sprite.
    tint: FColor,
}

/// A text of the HUD and where it lies.
#[derive(Clone, Debug)]
struct TextOfHud {
    /// The text.
    text: String,
    /// Where the text lies.
    place: Vec2,
}

/// Draws the world of a level between the last tick and this one by alpha: the walls, the door,
/// the pickups, the bombs, the explosions, the enemies, the player and the particles in the
/// world pass, the colliders and the debug marks in the overlay pass, and the HUD, the quit
/// question and the end screens in the ui pass.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, with the values it reads of the game"
)]
#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "the scene is drawn in one procedure, as in the Odin code"
)]
#[expect(
    clippy::cast_precision_loss,
    reason = "the world, the ticks and the projection are far below the size where f32 loses whole units"
)]
#[expect(
    clippy::large_types_passed_by_value,
    reason = "the world of the last tick is passed by value, as in the Odin code"
)]
#[expect(
    clippy::useless_let_if_seq,
    reason = "the values are set as the Odin procedure sets them"
)]
pub(crate) fn scene_game_draw(
    renderer: &mut Renderer,
    camera_fraction: Vec2,
    world_state: &SceneGameSimulationState,
    previous_tick_of_the_game: Option<PreviousTickOfGame>,
    alpha: f32,
    background_color: FColor,
    menu_item_spacing: f32,
    marked_color: FColor,
    unmarked_color: FColor,
    quit_choices: [QuitChoice; QUIT_CHOICE_KIND_COUNT],
    game_look: SceneGameLook,
    animation_ticks: i32,
    bomb_fuse_ticks: i32,
    bomb_size: i32,
    enemy_hits_to_die: [i32; ENEMY_KIND_COUNT],
    colliders_visible: bool,
    debug_enabled: bool,
    shake: i32,
    lives_left: i32,
    bomb_limit: i32,
    level: i32,
    enemies_left: i32,
    level_outcome: LevelOutcomeKind,
    quit_choice: QuitChoiceKind,
    pause: PauseKind,
    camera: Camera2D,
    logos: &[Logo; LOGO_MAX],
    projection_size: IVec2,
    fonts: &[Font; FONT_COUNT],
) {
    let camera_of_the_screen = Camera2D::new(IVec2::new(0, 0), CAMERA_ZOOM_OF_THE_SCREEN);
    renderer.world.camera = camera;
    renderer.world.camera_fraction = camera_fraction;
    renderer.overlay.camera = camera;
    renderer.overlay.camera_fraction = camera_fraction;
    renderer.ui.camera = camera_of_the_screen;
    renderer.post.pipeline.vertex_shader.shake = shake as f32 / FIXED_POINT_ONE as f32;
    let layer_size = read_layer_size_of_atlases(renderer.atlases.as_ref());
    let sprites_world = &mut renderer.world.sprites;
    let sprites_overlay = &mut renderer.overlay.sprites;
    let sprites_ui = &mut renderer.ui.sprites;
    let unit_of_the_world_units = METER / PIXELS_PER_METER;

    let mut screen_rect = convert_irect_to_frect(
        calculate_screen_rect_in_world(camera, projection_size).unwrap_or_default(),
        1,
    );
    screen_rect.x += camera_fraction.x;
    screen_rect.y += camera_fraction.y;
    let debug_colliders_visible = colliders_visible && debug_enabled;

    const COLLIDER_BORDER: i32 = 1;
    let n_patch_info_collider = NPatchInfo::new(
        frame_of_sprite(AtlasSpriteKind::Collider0),
        COLLIDER_BORDER,
        COLLIDER_BORDER,
        COLLIDER_BORDER,
        COLLIDER_BORDER,
    );

    for cell_of_the_wall in read_first(
        &world_state.level_grid.walls_solid,
        world_state.level_grid.wall_solid_count,
    ) {
        let frect_of_the_sprite = convert_irect_to_frect(
            calculate_collider_of_size_in_cell(*cell_of_the_wall, TILE_SIZE, TILE_SIZE),
            unit_of_the_world_units,
        );
        if check_collision_frecs(frect_of_the_sprite, screen_rect) {
            const WALL_SOLID_ATLAS_SPRITE: AtlasSpriteKind = AtlasSpriteKind::UnbreakableWall0;
            draw_texture_rec(
                sprites_world,
                ATLAS_INDEX,
                layer_size,
                frame_of_sprite(WALL_SOLID_ATLAS_SPRITE),
                Vec2::new(frect_of_the_sprite.x, frect_of_the_sprite.y),
                NO_TINT_COLOR,
            );
        }
    }

    let wall_destructible_count = world_state.level_grid.wall_destructible_count;
    for wall_destructible in read_first(
        &world_state.level_grid.walls_destructible,
        wall_destructible_count,
    ) {
        if !wall_destructible.standing {
            continue;
        }

        let frect_of_the_sprite = convert_irect_to_frect(
            calculate_collider_of_size_in_cell(wall_destructible.cell, TILE_SIZE, TILE_SIZE),
            unit_of_the_world_units,
        );
        if check_collision_frecs(frect_of_the_sprite, screen_rect) {
            const WALL_DESTRUCTIBLE_ATLAS_SPRITE: AtlasSpriteKind = AtlasSpriteKind::BreakableWall0;
            draw_texture_rec(
                sprites_world,
                ATLAS_INDEX,
                layer_size,
                frame_of_sprite(WALL_DESTRUCTIBLE_ATLAS_SPRITE),
                Vec2::new(frect_of_the_sprite.x, frect_of_the_sprite.y),
                NO_TINT_COLOR,
            );
        }
    }

    let door = world_state.level_grid.door;
    let frect_of_the_door = convert_irect_to_frect(
        calculate_collider_of_size_in_cell(door.cell, TILE_SIZE, TILE_SIZE),
        unit_of_the_world_units,
    );
    let level_size = world_state.level_grid.level_size;
    let the_door_is_in_the_level =
        check_collision_point_rec(door.cell, IRect::new(0, 0, level_size.x, level_size.y));
    let the_door_is_shown = door.visible && the_door_is_in_the_level;
    if the_door_is_shown && check_collision_frecs(frect_of_the_door, screen_rect) {
        const DOOR_ATLAS_SPRITE: AtlasSpriteKind = AtlasSpriteKind::Door0;
        draw_texture_rec(
            sprites_world,
            ATLAS_INDEX,
            layer_size,
            frame_of_sprite(DOOR_ATLAS_SPRITE),
            Vec2::new(frect_of_the_door.x, frect_of_the_door.y),
            NO_TINT_COLOR,
        );
    }

    const PICKUP_FLICKERS_PER_SECOND: i32 = 4;
    let ticks_of_one_flicker = TICKS_PER_SECOND / PICKUP_FLICKERS_PER_SECOND;
    let the_pickups_show_in_the_flicker =
        world_state.ticks_of_the_level % ticks_of_one_flicker * 2 < ticks_of_one_flicker;

    const BOMB_ATLAS_SPRITE: AtlasSpriteKind = AtlasSpriteKind::Bomb0;
    const LIFE_ATLAS_SPRITE: AtlasSpriteKind = AtlasSpriteKind::Life0;
    if the_pickups_show_in_the_flicker {
        for index in 0..world_state.level_grid.pickup_count {
            let Some(pickup) = world_state.level_grid.pickups.get(index) else {
                continue;
            };
            if !pickup.visible {
                continue;
            }

            let frect_of_the_sprite = convert_irect_to_frect(
                calculate_collider_of_size_in_cell(pickup.cell, TILE_SIZE, TILE_SIZE),
                unit_of_the_world_units,
            );
            if check_collision_frecs(frect_of_the_sprite, screen_rect) {
                const PICKUP_ATLAS_SPRITES: [AtlasSpriteKind; PICKUP_KIND_COUNT] =
                    [BOMB_ATLAS_SPRITE, LIFE_ATLAS_SPRITE];
                let atlas_sprite_of_the_pickup =
                    *read_of_pickup_kind(&PICKUP_ATLAS_SPRITES, pickup.kind);
                draw_texture_rec(
                    sprites_world,
                    ATLAS_INDEX,
                    layer_size,
                    frame_of_sprite(atlas_sprite_of_the_pickup),
                    Vec2::new(frect_of_the_sprite.x, frect_of_the_sprite.y),
                    NO_TINT_COLOR,
                );
            }
        }
    }

    let previous_tick_taken = previous_tick_of_the_game.is_some();
    let previous_tick = previous_tick_of_the_game.unwrap_or_default();
    for index in 0..world_state.bomb_count {
        let Some(bomb) = world_state.bombs.get(index) else {
            continue;
        };
        if !bomb.lit {
            continue;
        }

        let mut progress_of_the_animation = calculate_progress_of_animation(
            (bomb_fuse_ticks - bomb.fuse_tick) % animation_ticks,
            animation_ticks,
        );
        let bomb_of_the_previous_tick = read_at(&previous_tick.bombs, index);
        let fuse_tick_of_the_previous_tick = bomb_of_the_previous_tick.fuse_tick;
        if previous_tick_taken
            && index < previous_tick.bomb_count
            && bomb_of_the_previous_tick.lit
            && fuse_tick_of_the_previous_tick == bomb.fuse_tick + 1
        {
            progress_of_the_animation = calculate_lerp(
                calculate_progress_of_animation(
                    (bomb_fuse_ticks - fuse_tick_of_the_previous_tick) % animation_ticks,
                    animation_ticks,
                ),
                progress_of_the_animation,
                alpha,
            );
        }

        let frect_of_the_sprite = calculate_frect_of_beating_collider(
            convert_irect_to_frect(
                calculate_collider_of_size_in_cell(bomb.cell, bomb_size, TILE_SIZE),
                unit_of_the_world_units,
            ),
            progress_of_the_animation,
        );
        if check_collision_frecs(frect_of_the_sprite, screen_rect) {
            draw_texture_dest(
                sprites_world,
                ATLAS_INDEX,
                layer_size,
                frame_of_sprite(BOMB_ATLAS_SPRITE),
                frect_of_the_sprite,
                NO_TINT_COLOR,
            );
        }
    }

    const EXPLOSION_ATLAS_SPRITE: AtlasSpriteKind = AtlasSpriteKind::Explosion0;
    for explosion_index in 0..world_state.explosion_count {
        let Some(explosion) = world_state.explosions.get(explosion_index) else {
            continue;
        };
        for (arm_index, arm_length) in explosion.arms.into_iter().enumerate() {
            for length in 0..=arm_length {
                if length == 0 && arm_index > 0 {
                    continue;
                }

                let frect_of_the_sprite = convert_irect_to_frect(
                    calculate_collider_of_size_in_cell(
                        calculate_cell_of_arm(explosion.cell, arm_index, length),
                        TILE_SIZE,
                        TILE_SIZE,
                    ),
                    unit_of_the_world_units,
                );
                if check_collision_frecs(frect_of_the_sprite, screen_rect) {
                    draw_texture_rec(
                        sprites_world,
                        ATLAS_INDEX,
                        layer_size,
                        frame_of_sprite(EXPLOSION_ATLAS_SPRITE),
                        Vec2::new(frect_of_the_sprite.x, frect_of_the_sprite.y),
                        NO_TINT_COLOR,
                    );
                }
            }
        }
    }

    let unit_of_the_world = unit_of_the_world_units as f32;
    for index in 0..world_state.enemy_count {
        let Some(enemy) = world_state.enemies.get(index) else {
            continue;
        };
        if !enemy.alive {
            continue;
        }

        let mut color = ENEMY_COLOR;
        if enemy.hits_left < *read_of_enemy_kind(&enemy_hits_to_die, enemy.kind) {
            color = game_look.enemy_hit_color;
        }

        let collider_of_the_enemy = enemy.collider;
        let mut corner_of_the_enemy = Vec2::new(
            collider_of_the_enemy.x as f32,
            collider_of_the_enemy.y as f32,
        );
        let mut progress_of_the_animation =
            calculate_progress_of_animation(enemy.animation_tick, animation_ticks);
        let enemy_of_the_previous_tick = read_at(&previous_tick.enemies, index);
        if previous_tick_taken
            && index < previous_tick.enemy_count
            && enemy_of_the_previous_tick.alive
            && enemy_of_the_previous_tick.kind == enemy.kind
        {
            corner_of_the_enemy = calculate_place_between_ticks(
                enemy_of_the_previous_tick.corner,
                IVec2::new(collider_of_the_enemy.x, collider_of_the_enemy.y),
                alpha,
                calculate_distance_per_tick(enemy.max_speed),
            );
            progress_of_the_animation = calculate_lerp(
                calculate_progress_of_animation(
                    enemy_of_the_previous_tick.animation_tick,
                    animation_ticks,
                ),
                progress_of_the_animation,
                alpha,
            );
        }

        let mut frect = FRect::new(
            corner_of_the_enemy.x / unit_of_the_world,
            corner_of_the_enemy.y / unit_of_the_world,
            collider_of_the_enemy.w as f32 / unit_of_the_world,
            collider_of_the_enemy.h as f32 / unit_of_the_world,
        );
        if enemy.velocity != IVec2::ZERO {
            frect = calculate_frect_of_beating_collider(frect, progress_of_the_animation);
        }

        if check_collision_frecs(frect, screen_rect) {
            let atlas_sprite_of_the_enemy = *read_of_enemy_kind(&ENEMY_ATLAS_SPRITES, enemy.kind);
            draw_texture_dest(
                sprites_world,
                ATLAS_INDEX,
                layer_size,
                frame_of_sprite(atlas_sprite_of_the_enemy),
                frect,
                color,
            );
        }
    }

    let player = world_state.player;
    let the_player_has_lives = is_player_with_lives(player.lives);
    if the_player_has_lives {
        let mut corner_of_the_player =
            Vec2::new(player.collider.x as f32, player.collider.y as f32);
        if previous_tick_taken {
            corner_of_the_player = calculate_place_between_ticks(
                previous_tick.player_corner,
                IVec2::new(player.collider.x, player.collider.y),
                alpha,
                calculate_distance_per_tick(player.max_speed),
            );
        }

        let mut tilt_of_the_player: f32 = 0.0;
        if player.velocity != IVec2::ZERO {
            tilt_of_the_player = calculate_tilt_of_walking_player(corner_of_the_player);
        }

        let frect_of_the_player = FRect::new(
            corner_of_the_player.x / unit_of_the_world,
            corner_of_the_player.y / unit_of_the_world,
            player.collider.w as f32 / unit_of_the_world,
            player.collider.h as f32 / unit_of_the_world,
        );
        if check_collision_frecs(frect_of_the_player, screen_rect) {
            draw_texture_pro(
                sprites_world,
                ATLAS_INDEX,
                layer_size,
                frame_of_sprite(PLAYER_ATLAS_SPRITE),
                FRect::new(
                    frect_of_the_player.x + frect_of_the_player.w / 2.0,
                    frect_of_the_player.y + frect_of_the_player.h / 2.0,
                    frect_of_the_player.w,
                    frect_of_the_player.h,
                ),
                Vec2::new(frect_of_the_player.w / 2.0, frect_of_the_player.h / 2.0),
                tilt_of_the_player,
                PLAYER_COLOR,
            );
        }
    }

    let mut index_of_the_previous_particle: usize = 0;
    for index in 0..world_state.particle_count {
        let Some(particle) = world_state.particles.get(index) else {
            continue;
        };
        let mut share_of_the_life_left =
            (particle.ticks_left as f32 / particle.ticks_total as f32).clamp(0.0, 1.0);
        let place = particle.place;
        let mut place_between_the_ticks = Vec2::new(place.x as f32, place.y as f32);
        let mut angle_in_radians = particle.angle as f32 / PARTICLE_ANGLE_UNIT as f32 * TAU;
        while index_of_the_previous_particle < previous_tick.particle_count
            && read_at(&previous_tick.particles, index_of_the_previous_particle).ticks_left <= 1
        {
            index_of_the_previous_particle += 1;
        }

        let previous_particle = read_at(&previous_tick.particles, index_of_the_previous_particle);
        let ticks_left_of_the_previous_particle = previous_particle.ticks_left;
        let ticks_total_of_the_previous_particle = previous_particle.ticks_total;
        if previous_tick_taken
            && index_of_the_previous_particle < previous_tick.particle_count
            && ticks_total_of_the_previous_particle == particle.ticks_total
            && ticks_left_of_the_previous_particle == particle.ticks_left + 1
        {
            place_between_the_ticks =
                calculate_place_between_ticks(previous_particle.place, place, alpha, TILE_SIZE);
            angle_in_radians = calculate_angle_lerp(
                previous_particle.angle as f32 / PARTICLE_ANGLE_UNIT as f32 * TAU,
                angle_in_radians,
                alpha,
            );
            share_of_the_life_left = calculate_lerp(
                (ticks_left_of_the_previous_particle as f32
                    / ticks_total_of_the_previous_particle as f32)
                    .clamp(0.0, 1.0),
                share_of_the_life_left,
                alpha,
            );
        }

        index_of_the_previous_particle += 1;

        let size = particle.size as f32 / unit_of_the_world * share_of_the_life_left;
        let mut color = NO_TINT_COLOR;
        color.a *= share_of_the_life_left;
        let center = Vec2::new(
            place_between_the_ticks.x / unit_of_the_world,
            place_between_the_ticks.y / unit_of_the_world,
        );
        let frect_of_the_particle =
            FRect::new(center.x - size / 2.0, center.y - size / 2.0, size, size);
        if check_collision_frecs(frect_of_the_particle, screen_rect) {
            draw_texture_pro(
                sprites_world,
                ATLAS_INDEX,
                layer_size,
                frame_of_sprite(EXPLOSION_ATLAS_SPRITE),
                FRect::new(center.x, center.y, size, size),
                Vec2::new(size / 2.0, size / 2.0),
                angle_in_radians.to_degrees(),
                color,
            );
        }
    }

    let size_of_the_logo = logos
        .get(DIMPACT_LOGO_ID.0)
        .map_or_default(|logo| logo.size);
    if the_door_is_shown {
        let scale_of_the_logo = frect_of_the_door.w / size_of_the_logo.x as f32;
        let height_of_the_logo = size_of_the_logo.y as f32 * scale_of_the_logo;
        let frect_of_the_logo = FRect::new(
            frect_of_the_door.x,
            frect_of_the_door.y - height_of_the_logo,
            frect_of_the_door.w,
            height_of_the_logo,
        );
        if check_collision_frecs(frect_of_the_logo, screen_rect) {
            draw_texture_ex(
                sprites_world,
                DIMPACT_LOGO_ID,
                Vec2::new(frect_of_the_logo.x, frect_of_the_logo.y),
                scale_of_the_logo,
                NO_TINT_COLOR,
                logos,
                layer_size,
            );
        }
    }

    draw_texture_rec(
        &mut renderer.post.frames,
        0,
        IVec2::new(1, 1),
        FRect::new(0.0, 0.0, 1.0, 1.0),
        Vec2::new(0.0, 0.0),
        NO_TINT_COLOR,
    );

    if debug_colliders_visible {
        const COLLIDER_COLOR: FColor = FColor {
            r: 1.0,
            g: 0.15,
            b: 0.15,
            a: 0.9,
        };
        for wall_destructible in read_first(
            &world_state.level_grid.walls_destructible,
            wall_destructible_count,
        ) {
            if !wall_destructible.standing {
                continue;
            }

            let wall =
                calculate_collider_of_size_in_cell(wall_destructible.cell, TILE_SIZE, TILE_SIZE);

            const WALL_COLLIDER_INSET: i32 = METER / PIXELS_PER_METER;
            let frect_of_the_sprite = convert_irect_to_frect(
                IRect::new(
                    wall.x + WALL_COLLIDER_INSET,
                    wall.y + WALL_COLLIDER_INSET,
                    wall.w - 2 * WALL_COLLIDER_INSET,
                    wall.h - 2 * WALL_COLLIDER_INSET,
                ),
                unit_of_the_world_units,
            );
            if check_collision_frecs(frect_of_the_sprite, screen_rect) {
                draw_texture_n_patch(
                    sprites_overlay,
                    ATLAS_INDEX,
                    layer_size,
                    n_patch_info_collider,
                    frect_of_the_sprite,
                    COLLIDER_COLOR,
                );
            }
        }

        for index in 0..world_state.bomb_count {
            let Some(bomb) = world_state.bombs.get(index) else {
                continue;
            };
            if !bomb.lit {
                continue;
            }

            let frect_of_the_sprite = convert_irect_to_frect(
                calculate_collider_of_size_in_cell(bomb.cell, bomb_size, TILE_SIZE),
                unit_of_the_world_units,
            );
            if check_collision_frecs(frect_of_the_sprite, screen_rect) {
                draw_texture_n_patch(
                    sprites_overlay,
                    ATLAS_INDEX,
                    layer_size,
                    n_patch_info_collider,
                    frect_of_the_sprite,
                    COLLIDER_COLOR,
                );
            }
        }

        for enemy in world_state.enemies.iter().take(world_state.enemy_count) {
            if !enemy.alive {
                continue;
            }

            let frect_of_the_sprite =
                convert_irect_to_frect(enemy.collider, unit_of_the_world_units);
            if check_collision_frecs(frect_of_the_sprite, screen_rect) {
                draw_texture_n_patch(
                    sprites_overlay,
                    ATLAS_INDEX,
                    layer_size,
                    n_patch_info_collider,
                    frect_of_the_sprite,
                    COLLIDER_COLOR,
                );
            }
        }

        if the_player_has_lives {
            let frect_of_the_sprite =
                convert_irect_to_frect(player.collider, unit_of_the_world_units);
            if check_collision_frecs(frect_of_the_sprite, screen_rect) {
                draw_texture_n_patch(
                    sprites_overlay,
                    ATLAS_INDEX,
                    layer_size,
                    n_patch_info_collider,
                    frect_of_the_sprite,
                    COLLIDER_COLOR,
                );
            }
        }
    }

    if debug_enabled {
        const CULL_COLOR: FColor = FColor {
            r: 1.0,
            g: 0.55,
            b: 0.0,
            a: 1.0,
        };
        draw_texture_n_patch(
            sprites_overlay,
            ATLAS_INDEX,
            layer_size,
            n_patch_info_collider,
            screen_rect,
            CULL_COLOR,
        );

        if the_door_is_in_the_level && check_collision_frecs(frect_of_the_door, screen_rect) {
            const DOOR_MARKER_COLOR: FColor = FColor {
                r: 0.1,
                g: 0.9,
                b: 0.3,
                a: 1.0,
            };
            draw_texture_n_patch(
                sprites_overlay,
                ATLAS_INDEX,
                layer_size,
                n_patch_info_collider,
                frect_of_the_door,
                DOOR_MARKER_COLOR,
            );
        }

        for enemy in world_state.enemies.iter().take(world_state.enemy_count) {
            if !enemy.alive || enemy.state_kind != EnemyStateKind::Moving {
                continue;
            }

            let path_step = enemy.path_step;
            let path_length = enemy.path_length;
            let mut point_from = calculate_center_collider(enemy.collider);
            for cell_of_the_path in enemy.path.iter().take(path_length).skip(path_step) {
                let point_to = calculate_center_collider(calculate_collider_of_size_in_cell(
                    *cell_of_the_path,
                    TILE_SIZE,
                    TILE_SIZE,
                ));
                let corner = IVec2::new(point_to.x, point_from.y);
                let pieces = [[point_from, corner], [corner, point_to]];
                for [piece_start, piece_end] in pieces {
                    if piece_start == piece_end {
                        continue;
                    }

                    const LINE_THICKNESS: i32 = METER / PIXELS_PER_METER;
                    let frect_of_the_sprite = convert_irect_to_frect(
                        IRect::new(
                            piece_start.x.min(piece_end.x) - LINE_THICKNESS / 2,
                            piece_start.y.min(piece_end.y) - LINE_THICKNESS / 2,
                            (piece_end.x - piece_start.x).abs() + LINE_THICKNESS,
                            (piece_end.y - piece_start.y).abs() + LINE_THICKNESS,
                        ),
                        unit_of_the_world_units,
                    );
                    if check_collision_frecs(frect_of_the_sprite, screen_rect) {
                        const PATH_COLOR: FColor = FColor {
                            r: 0.0,
                            g: 0.0,
                            b: 0.45,
                            a: 1.0,
                        };
                        draw_texture_dest(
                            sprites_overlay,
                            ATLAS_INDEX,
                            layer_size,
                            frame_of_sprite(AtlasSpriteKind::Line0),
                            frect_of_the_sprite,
                            PATH_COLOR,
                        );
                    }
                }
                point_from = point_to;
            }
        }
    }

    let screen_rect_of_the_hud = convert_irect_to_frect(
        calculate_screen_rect_in_world(camera_of_the_screen, projection_size).unwrap_or_default(),
        1,
    );
    let text_of_the_lives = format!("{lives_left}/{LIVES_MAX}");
    let size_of_the_text_of_the_lives =
        calculate_size_of_text(HUD_FONT_ID, &text_of_the_lives, fonts);

    const ICON_MARGIN: f32 = 4.0;
    let x_of_the_text_of_the_lives =
        projection_size.x as f32 - ICON_MARGIN - size_of_the_text_of_the_lives.x;

    const ICON_GAP: f32 = 2.0;
    const ICON_SIZE: f32 = 8.0;
    let icons_of_the_hud = [
        IconOfHud {
            atlas_sprite: AtlasSpriteKind::Fill0,
            dest: FRect::new(0.0, 0.0, projection_size.x as f32, game_look.hud_height),
            tint: background_color,
        },
        IconOfHud {
            atlas_sprite: BOMB_ATLAS_SPRITE,
            dest: FRect::new(ICON_MARGIN, ICON_MARGIN, ICON_SIZE, ICON_SIZE),
            tint: NO_TINT_COLOR,
        },
        IconOfHud {
            atlas_sprite: LIFE_ATLAS_SPRITE,
            dest: FRect::new(
                x_of_the_text_of_the_lives - ICON_GAP - ICON_SIZE,
                ICON_MARGIN,
                ICON_SIZE,
                ICON_SIZE,
            ),
            tint: PLAYER_COLOR,
        },
    ];
    for icon in icons_of_the_hud {
        if !check_collision_frecs(icon.dest, screen_rect_of_the_hud) {
            continue;
        }

        draw_texture_dest(
            sprites_ui,
            ATLAS_INDEX,
            layer_size,
            frame_of_sprite(icon.atlas_sprite),
            icon.dest,
            icon.tint,
        );
    }

    let text_of_the_bombs = format!("{bomb_limit}/{BOMB_MAX}");
    let text_of_the_level = format!("LEVEL {level}/{LEVEL_MAX}");
    let text_of_the_count = format!("enemies left {enemies_left}");
    let font_size_of_the_hud = fonts
        .get(HUD_FONT_ID.0)
        .map_or(0.0, |font| font.description.size);
    let size_of_the_text_of_the_bombs =
        calculate_size_of_text(HUD_FONT_ID, &text_of_the_bombs, fonts);
    let size_of_the_text_of_the_level =
        calculate_size_of_text(HUD_FONT_ID, &text_of_the_level, fonts);
    let size_of_the_text_of_the_count =
        calculate_size_of_text(HUD_FONT_ID, &text_of_the_count, fonts);

    const TEXT_MARGIN_BETWEEN_LINES: f32 = 7.0;
    const TEXT_MARGIN_TOP: f32 = 1.0;
    let texts_of_the_hud = [
        TextOfHud {
            place: Vec2::new(
                ICON_MARGIN + ICON_SIZE + ICON_GAP,
                ICON_MARGIN + (ICON_SIZE - size_of_the_text_of_the_bombs.y) / 2.0,
            ),
            text: text_of_the_bombs,
        },
        TextOfHud {
            place: Vec2::new(
                (projection_size.x as f32 - size_of_the_text_of_the_level.x) / 2.0,
                TEXT_MARGIN_TOP,
            ),
            text: text_of_the_level,
        },
        TextOfHud {
            place: Vec2::new(
                (projection_size.x as f32 - size_of_the_text_of_the_count.x) / 2.0,
                TEXT_MARGIN_TOP + TEXT_MARGIN_BETWEEN_LINES,
            ),
            text: text_of_the_count,
        },
        TextOfHud {
            place: Vec2::new(
                x_of_the_text_of_the_lives,
                ICON_MARGIN + (ICON_SIZE - size_of_the_text_of_the_lives.y) / 2.0,
            ),
            text: text_of_the_lives,
        },
    ];
    for text_of_the_hud in &texts_of_the_hud {
        let place_of_the_text =
            calculate_place_on_texels_of_font(text_of_the_hud.place, HUD_FONT_ID, fonts);

        draw_text_ex(
            sprites_ui,
            HUD_FONT_ID,
            &text_of_the_hud.text,
            place_of_the_text,
            font_size_of_the_hud,
            NO_TINT_COLOR,
            fonts,
            layer_size,
        );
    }

    if pause == PauseKind::QuitQuestion {
        const QUIT_QUESTION_MESSAGE: &str = "quit?";
        draw_message_in_middle_of_view(
            sprites_ui,
            QUIT_QUESTION_MESSAGE,
            background_color,
            screen_rect_of_the_hud,
            fonts,
            layer_size,
        );
        let quit_choices_with_their_places = calculate_places_of_buttons_of_quit_question(
            quit_choices,
            menu_item_spacing,
            fonts,
            projection_size,
        );
        for quit_choice_kind in QUIT_CHOICE_KINDS {
            let mut color = unmarked_color;
            if quit_choice_kind == quit_choice {
                color = marked_color;
            }

            let answer_of_the_question =
                read_of_quit_choice_kind(&quit_choices_with_their_places, quit_choice_kind);
            draw_text_with_an_outline(
                sprites_ui,
                Vec2::new(
                    answer_of_the_question.place.x,
                    answer_of_the_question.place.y,
                ),
                color,
                background_color,
                answer_of_the_question.text,
                TEXT_FONT_ID,
                fonts,
                layer_size,
            );
        }
        return;
    }

    match level_outcome {
        LevelOutcomeKind::None => {}
        LevelOutcomeKind::Lost => {
            const LOSS_MESSAGE: &str = "player loses!";
            draw_end_screen(
                sprites_ui,
                background_color,
                marked_color,
                LOSS_MESSAGE,
                game_look.restart_button_text,
                calculate_place_of_button_of_end_screen(
                    0,
                    game_look.restart_button_text,
                    menu_item_spacing,
                    fonts,
                    projection_size,
                ),
                screen_rect_of_the_hud,
                fonts,
                layer_size,
            );
        }
        LevelOutcomeKind::Won => {
            const WIN_MESSAGE: &str = "player wins!";
            draw_end_screen(
                sprites_ui,
                background_color,
                marked_color,
                WIN_MESSAGE,
                game_look.next_level_button_text,
                calculate_place_of_button_of_end_screen(
                    0,
                    game_look.next_level_button_text,
                    menu_item_spacing,
                    fonts,
                    projection_size,
                ),
                screen_rect_of_the_hud,
                fonts,
                layer_size,
            );
        }
    }
}

/// Uploads the sprites of the frame and draws the world, the shaken frame, the overlay, the ui
/// and the debug interface into the final frame texture, and shows it in the window.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, with the surface and the debug interface wgpu needs"
)]
#[expect(
    clippy::too_many_lines,
    reason = "the frame is drawn in one procedure, as in the Odin code"
)]
pub(crate) fn scene_game_render_frame(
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
    time_in_seconds: f32,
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

    let world_sprites_uploaded = upload_to_instance_buffer(
        gpu_device,
        &mut renderer.world.sprites_buffer,
        bytemuck::cast_slice(&renderer.world.sprites),
    );
    let post_frames_uploaded = upload_to_instance_buffer(
        gpu_device,
        &mut renderer.post.frames_buffer,
        bytemuck::cast_slice(&renderer.post.frames),
    );
    let overlay_sprites_uploaded = upload_to_instance_buffer(
        gpu_device,
        &mut renderer.overlay.sprites_buffer,
        bytemuck::cast_slice(&renderer.overlay.sprites),
    );
    let ui_sprites_uploaded = upload_to_instance_buffer(
        gpu_device,
        &mut renderer.ui.sprites_buffer,
        bytemuck::cast_slice(&renderer.ui.sprites),
    );

    renderer.world.pipeline = SpritePipeline {
        vertex_shader: ShaderSpriteVertex::new(
            calculate_view_projection(renderer.world.camera, projection)
                * Mat4::from_translation(Vec3::new(
                    -renderer.world.camera_fraction.x,
                    -renderer.world.camera_fraction.y,
                    0.0,
                )),
        ),
    };
    draw_world_pass(
        &mut frame_targets.command_buffer,
        &renderer.world,
        renderer.quad_geometry.as_ref(),
        renderer.atlases.as_ref().map(|atlases| &atlases.texture),
        renderer.sampler.as_ref(),
        background_color,
        world_sprites_uploaded,
        gpu_device,
        renderer.bindings.as_ref(),
    );

    renderer.post.pipeline = PostPipeline {
        vertex_shader: ShaderShakeVertex::new(
            time_in_seconds,
            renderer.post.pipeline.vertex_shader.shake,
        ),
    };
    draw_post_pass(
        &mut frame_targets,
        &renderer.post,
        renderer.quad_geometry.as_ref(),
        renderer.world.target.as_ref(),
        renderer.sampler.as_ref(),
        background_color,
        post_frames_uploaded,
        gpu_device,
        renderer.bindings.as_ref(),
    );

    renderer.overlay.pipeline = SpritePipeline {
        vertex_shader: ShaderSpriteVertex::new(
            calculate_view_projection(renderer.overlay.camera, projection)
                * Mat4::from_translation(Vec3::new(
                    -renderer.overlay.camera_fraction.x,
                    -renderer.overlay.camera_fraction.y,
                    0.0,
                )),
        ),
    };
    draw_overlay_pass(
        &mut frame_targets,
        &renderer.overlay,
        renderer.quad_geometry.as_ref(),
        renderer.atlases.as_ref().map(|atlases| &atlases.texture),
        renderer.sampler.as_ref(),
        background_color,
        overlay_sprites_uploaded,
        gpu_device,
        renderer.bindings.as_ref(),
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
        LoadOpKind::Load,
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

/// Runs a tick of the game scene with the commands of the tick: pauses, asks for the next level
/// or a restart on the end screens, runs the world, and turns its events into sounds, a shake,
/// a lost level, a won level or the game won scene.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "the tick of the scene runs in one procedure, as in the Odin code"
)]
pub(crate) fn scene_game_update(
    world_state: &mut SceneGameSimulationState,
    commands: &VecDeque<InputCommand>,
    game_settings: GameSettings,
    game: &mut GameInfo<'_>,
) -> SceneGameResult {
    let mut result =
        SceneGameResult::new([false; SOUND_KIND_COUNT], false, SceneGameRequestKind::None);
    world_state.events.clear();
    let mut direction_of_the_player = IVec2::ZERO;
    let mut drop_bomb = false;
    let mut choose_requested = false;
    let mut next_level_button_selected = false;
    let mut restart_button_selected = false;
    for command in commands {
        #[expect(
            clippy::wildcard_enum_match_arm,
            reason = "as the partial switch of the Odin code, the other commands are not read by the game scene"
        )]
        match command {
            InputCommand::RequestPauseOnOff => match game.pause {
                PauseKind::None => game.pause = PauseKind::Paused,
                PauseKind::Paused => game.pause = PauseKind::None,
                PauseKind::QuitQuestion => {}
            },
            InputCommand::KeyMoveUp => {
                direction_of_the_player.y = (direction_of_the_player.y - 1).max(-1);
            }
            InputCommand::KeyMoveDown => {
                direction_of_the_player.y = (direction_of_the_player.y + 1).min(1);
            }
            InputCommand::KeyMoveLeft => {
                direction_of_the_player.x = (direction_of_the_player.x - 1).max(-1);
            }
            InputCommand::KeyMoveRight => {
                direction_of_the_player.x = (direction_of_the_player.x + 1).min(1);
            }
            InputCommand::KeyDropBomb => drop_bomb = true,
            InputCommand::KeyChoose => choose_requested = true,
            InputCommand::SceneGameNextLevelButtonSelected => next_level_button_selected = true,
            InputCommand::SceneGameRestartButtonSelected => restart_button_selected = true,
            _ => {}
        }
    }

    if game.level_outcome == LevelOutcomeKind::Won
        && (choose_requested || next_level_button_selected)
    {
        result.request = SceneGameRequestKind::NextLevel;
        return result;
    }

    if game.level_outcome == LevelOutcomeKind::Lost && (choose_requested || restart_button_selected)
    {
        result.request = SceneGameRequestKind::Restart;
        return result;
    }

    if game.level_outcome == LevelOutcomeKind::None && game.pause == PauseKind::None {
        process_tick_scene_game(
            world_state,
            direction_of_the_player,
            drop_bomb,
            game_settings,
        );
    }

    let level_outcome_before_the_tick: LevelOutcomeKind = game.level_outcome;
    let mut the_player_reached_the_door = false;
    for event in &world_state.events {
        match event {
            SceneGameEvent::BatDied(_)
            | SceneGameEvent::SkeletonDied(_)
            | SceneGameEvent::SlimeDied(_) => {
                add_sound_to_play(&mut result.sounds_to_play, SoundKind::EnemyDeath);
            }
            SceneGameEvent::BombExploded(_) => {
                game.shake = game_settings.shake_at_an_explosion;
                add_sound_to_play(&mut result.sounds_to_play, SoundKind::BombExplosion);
            }
            SceneGameEvent::NecromancerDied(_) => {
                add_sound_to_play(&mut result.sounds_to_play, SoundKind::NecromancerDeath);
            }
            SceneGameEvent::PlayerDied(_) => {
                add_sound_to_play(&mut result.sounds_to_play, SoundKind::PlayerDeath);
            }
            SceneGameEvent::PlayerReachedTheDoor(_) => {
                the_player_reached_the_door = true;
                add_sound_to_play(&mut result.sounds_to_play, SoundKind::Door);
            }
            SceneGameEvent::PlayerTookAPickup(_) => {
                add_sound_to_play(&mut result.sounds_to_play, SoundKind::Pickup);
            }
            SceneGameEvent::PlayerTookAStep(_) => {
                add_sound_to_play(&mut result.sounds_to_play, SoundKind::Footstep);
            }
            SceneGameEvent::PlayerIsOutOfLives(_) => {
                game.level_outcome = LevelOutcomeKind::Lost;
            }
        }
    }

    determine_progress_based_on_world(
        game,
        world_state.enemies_alive,
        world_state.player.lives,
        world_state.player.bomb_limit,
    );
    result.music_stops = game.level_outcome == LevelOutcomeKind::Lost
        && level_outcome_before_the_tick != LevelOutcomeKind::Lost;
    game.shake = (game.shake - game_settings.shake_fade_per_tick).max(0);
    if !the_player_reached_the_door || game.level_outcome == LevelOutcomeKind::Lost {
        return result;
    }

    if game.level == LEVEL_MAX {
        game.shake = 0;
        result.request = SceneGameRequestKind::GameWon;
        result.music_stops = true;
        return result;
    }

    game.level_outcome = LevelOutcomeKind::Won;

    result
}

/// Returns the generator of the world of a level, seeded from the seed of the game and the
/// level.
#[must_use]
pub(crate) fn seed_generator_of_world(seed: u64, level: i32) -> DefaultRandomState {
    DefaultRandomState::new(seed.wrapping_add_signed(i64::from(level)))
}

/// Shows the level that was set up: the world runs, the level is not won or lost, the screen
/// does not shake, continue and start game are marked, the progress of the world shows and the
/// music starts.
pub(crate) fn show_level_that_was_set_up_on_game_screen(game: &mut GameInfo<'_>) {
    let Some(world_state_game) = read_world_state_of_game(game.current_scene.as_ref()) else {
        return;
    };
    let enemies_alive = world_state_game.enemies_alive;
    let lives = world_state_game.player.lives;
    let bomb_limit = world_state_game.player.bomb_limit;

    game.pause = PauseKind::None;
    game.level_outcome = LevelOutcomeKind::None;
    game.shake = 0;
    game.quit_choice = QuitChoiceKind::Continue;
    game.menu_choice = MenuChoiceKind::StartGame;
    determine_progress_based_on_world(game, enemies_alive, lives, bomb_limit);
    game.music_request = MusicRequestKind::Start;
}

/// Sets up the level of the game in the game scene and shows it.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn start_a_new_game_on_game_screen(
    game: &mut GameInfo<'_>,
    bombs_lit_at_a_time: i32,
    enemies_per_level: i32,
    enemy_hits_to_die: [i32; ENEMY_KIND_COUNT],
    enemy_max_speed_meters_per_second: i32,
    enemy_size: i32,
    level_at_the_start: i32,
    lives_at_the_start: i32,
    necromancer_spawn_ticks: i32,
    player_max_speed_meters_per_second: i32,
    player_size: i32,
    seed: u64,
    the_player_keeps_its_lives_and_bomb_limit: bool,
) {
    let level = game.level;
    let _level_set_up = try_set_up_a_new_game(
        &mut game.current_scene,
        bombs_lit_at_a_time,
        enemies_per_level,
        enemy_hits_to_die,
        enemy_max_speed_meters_per_second,
        enemy_size,
        level_at_the_start,
        lives_at_the_start,
        necromancer_spawn_ticks,
        player_max_speed_meters_per_second,
        player_size,
        seed,
        level,
        the_player_keeps_its_lives_and_bomb_limit,
    );

    show_level_that_was_set_up_on_game_screen(game);
}

/// Starts the level chosen on an end screen: the next level or the level the game starts at.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn start_level_chosen_on_end_screen(
    game: &mut GameInfo<'_>,
    bombs_lit_at_a_time: i32,
    enemies_per_level: i32,
    enemy_hits_to_die: [i32; ENEMY_KIND_COUNT],
    enemy_max_speed_meters_per_second: i32,
    enemy_size: i32,
    level_at_the_start: i32,
    lives_at_the_start: i32,
    necromancer_spawn_ticks: i32,
    player_max_speed_meters_per_second: i32,
    player_size: i32,
    seed: u64,
    level: i32,
    the_player_keeps_its_lives_and_bomb_limit: bool,
) {
    game.level = level;
    start_a_new_game_on_game_screen(
        game,
        bombs_lit_at_a_time,
        enemies_per_level,
        enemy_hits_to_die,
        enemy_max_speed_meters_per_second,
        enemy_size,
        level_at_the_start,
        lives_at_the_start,
        necromancer_spawn_ticks,
        player_max_speed_meters_per_second,
        player_size,
        seed,
        the_player_keeps_its_lives_and_bomb_limit,
    );
}

/// Throws the particles of a blast from random places of a cell in random directions.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn throw_particles_in_cell(
    cell: IVec2,
    particle_size_max: i32,
    particle_ticks_max: i32,
    particles_per_cell: i32,
    tile_size: i32,
    generator: &mut DefaultRandomState,
    result_particles: &mut [Particle],
    result_particle_count: &mut usize,
) {
    let irect = calculate_collider_of_size_in_cell(cell, tile_size, tile_size);
    for _ in 0..particles_per_cell {
        if *result_particle_count >= PARTICLE_MAX {
            return;
        }

        let random_number_between_place_x =
            get_random_i32_between(irect.x, irect.x + irect.w - 1, generator);
        let random_number_between_place_y =
            get_random_i32_between(irect.y, irect.y + irect.h - 1, generator);
        let random_number_between_direction_x =
            get_random_i32_between(-PARTICLE_DIRECTION_UNIT, PARTICLE_DIRECTION_UNIT, generator);
        let random_number_between_direction_y =
            get_random_i32_between(-PARTICLE_DIRECTION_UNIT, PARTICLE_DIRECTION_UNIT, generator);
        let random_number_between_angle =
            get_random_i32_between(0, PARTICLE_ANGLE_UNIT - 1, generator);
        let particle_spin_max: i32 = PARTICLE_ANGLE_UNIT / 20;
        let random_number_between_spin =
            get_random_i32_between(-particle_spin_max, particle_spin_max, generator);

        const PARTICLE_SIZE_MIN: i32 = 6 * METER / 100;
        let random_number_between_size =
            get_random_i32_between(PARTICLE_SIZE_MIN, particle_size_max, generator);

        const PARTICLE_TICKS_MIN: i32 = TICKS_PER_SECOND / 2;
        let random_number_between_ticks_total =
            get_random_i32_between(PARTICLE_TICKS_MIN, particle_ticks_max, generator);

        const PARTICLE_SPEED_AT_THE_THROW_METERS_PER_SECOND: i32 = METER / 4;
        let particle = Particle::new(
            IVec2::new(random_number_between_place_x, random_number_between_place_y),
            IVec2::new(
                random_number_between_direction_x,
                random_number_between_direction_y,
            ),
            PARTICLE_SPEED_AT_THE_THROW_METERS_PER_SECOND,
            random_number_between_angle,
            random_number_between_spin,
            random_number_between_size,
            random_number_between_ticks_total,
        );
        write_at(result_particles, *result_particle_count, particle);
        *result_particle_count += 1;
    }
}

/// Sets up a level of a new game in the game scene: the player keeps its lives and its bomb
/// limit from the level before, or starts with the lives and the bomb limit of the start.
///
/// Returns whether the level holds its door, its enemies and its pickups.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn try_set_up_a_new_game(
    scene_kind: &mut Option<SceneKind>,
    bombs_lit_at_a_time: i32,
    enemies_per_level: i32,
    enemy_hits_to_die: [i32; ENEMY_KIND_COUNT],
    enemy_max_speed_meters_per_second: i32,
    enemy_size: i32,
    level_at_the_start: i32,
    lives_at_the_start: i32,
    necromancer_spawn_ticks: i32,
    player_max_speed_meters_per_second: i32,
    player_size: i32,
    seed: u64,
    level: i32,
    the_player_keeps_its_lives_and_bomb_limit: bool,
) -> bool {
    let player_before = read_world_state_of_game(scene_kind.as_ref())
        .map_or_default(|world_state_game| world_state_game.player);

    let mut start_of_the_player = PlayerStart::new(lives_at_the_start, bombs_lit_at_a_time);
    if the_player_keeps_its_lives_and_bomb_limit {
        start_of_the_player.lives = player_before.lives;
        start_of_the_player.bomb_limit = player_before.bomb_limit;
    }

    try_set_up_level(
        scene_kind,
        enemies_per_level,
        enemy_hits_to_die,
        enemy_max_speed_meters_per_second,
        enemy_size,
        level_at_the_start,
        necromancer_spawn_ticks,
        player_max_speed_meters_per_second,
        player_size,
        seed,
        level,
        start_of_the_player,
    )
}

/// Switches to the game scene and sets up a level in its world.
///
/// Returns whether the level holds its door, its enemies and its pickups.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn try_set_up_level(
    scene_kind: &mut Option<SceneKind>,
    enemies_per_level: i32,
    enemy_hits_to_die: [i32; ENEMY_KIND_COUNT],
    enemy_max_speed_meters_per_second: i32,
    enemy_size: i32,
    level_at_the_start: i32,
    necromancer_spawn_ticks: i32,
    player_max_speed_meters_per_second: i32,
    player_size: i32,
    seed: u64,
    level: i32,
    start_of_the_player: PlayerStart,
) -> bool {
    let Some(world_state_game) = switch_world_to_scene_of_game(scene_kind) else {
        return false;
    };

    try_set_up_level_in_world(
        world_state_game,
        enemies_per_level,
        enemy_hits_to_die,
        enemy_max_speed_meters_per_second,
        enemy_size,
        level_at_the_start,
        necromancer_spawn_ticks,
        player_max_speed_meters_per_second,
        player_size,
        seed,
        level,
        start_of_the_player,
    )
}

/// Sets up a level in a world: its size, its generator, its pillars, its destructible walls,
/// the player on the start cell, the enemies in the corners and on free cells, the door under a
/// wall and the pickups under the other walls.
///
/// Returns whether the level holds its door, its enemies and its pickups.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
#[expect(
    clippy::too_many_lines,
    reason = "the level is set up in one procedure, as in the Odin code"
)]
#[expect(
    clippy::useless_let_if_seq,
    reason = "the values are set as the Odin procedure sets them"
)]
pub(crate) fn try_set_up_level_in_world(
    world_state_game: &mut SceneGameSimulationState,
    enemies_per_level: i32,
    enemy_hits_to_die: [i32; ENEMY_KIND_COUNT],
    enemy_max_speed_meters_per_second: i32,
    enemy_size: i32,
    level_at_the_start: i32,
    necromancer_spawn_ticks: i32,
    player_max_speed_meters_per_second: i32,
    player_size: i32,
    seed: u64,
    level: i32,
    start_of_the_player: PlayerStart,
) -> bool {
    const _: () = assert!(
        WALL_DESTRUCTIBLE_MAX
            >= LEVEL_COLUMN_MAX.unsigned_abs() as usize * LEVEL_ROW_MAX.unsigned_abs() as usize,
        "the destructible walls of the largest level do not fit their array"
    );

    const LEVELS_PER_EXTRA_SLIME: i32 = 3;
    const LEVELS_PER_NECROMANCER: i32 = 8;
    const LEVELS_PER_SKELETON: i32 = 4;
    const _: () = assert!(
        ENEMIES_PER_LEVEL_MAX
            + ((LEVEL_MAX - 1 + LEVELS_PER_EXTRA_SLIME - 1) / LEVELS_PER_EXTRA_SLIME
                + LEVEL_MAX / LEVELS_PER_SKELETON
                + LEVEL_MAX / LEVELS_PER_NECROMANCER)
                .unsigned_abs() as usize
            <= ENEMY_MAX,
        "the enemies of the last level do not fit their array"
    );

    let size_of_the_level = calculate_size_of_level(level, level_at_the_start, seed);
    world_state_game.level_grid.level_size = size_of_the_level;
    world_state_game.level_grid.random_state = seed_generator_of_world(seed, level);

    for row in 0..size_of_the_level.y {
        for column in 0..size_of_the_level.x {
            if !is_cell_a_pillar(column, row, size_of_the_level) {
                continue;
            }

            let level_grid = &mut world_state_game.level_grid;
            write_at(
                &mut level_grid.walls_solid,
                level_grid.wall_solid_count,
                IVec2::new(column, row),
            );
            level_grid.wall_solid_count += 1;
        }
    }

    let cells_of_the_enemies: [IVec2; ENEMIES_PER_LEVEL_MAX] = [
        calculate_free_cell_nearest_corner(IVec2::new(size_of_the_level.x - 2, 1)),
        calculate_free_cell_nearest_corner(IVec2::new(1, size_of_the_level.y - 2)),
    ];
    for row in 1..size_of_the_level.y - 1 {
        for column in 1..size_of_the_level.x - 1 {
            if is_cell_a_pillar(column, row, size_of_the_level) {
                continue;
            }

            let cell_in_the_level = IVec2::new(column, row);

            const START_CLEARING_CELLS: usize = 1;
            if is_target_cell_within_range(
                cell_in_the_level,
                START_CELL_OF_THE_PLAYER,
                START_CLEARING_CELLS,
            ) {
                continue;
            }

            const ENEMY_CLEARING_CELLS: usize = 2;
            if is_cell_within_range_of_a_cell(
                cell_in_the_level,
                &cells_of_the_enemies,
                ENEMY_CLEARING_CELLS,
            ) {
                continue;
            }

            if int_max(3, &mut world_state_game.level_grid.random_state) != 0 {
                continue;
            }

            put_a_destructible_wall_in_cell(
                &mut world_state_game.level_grid.walls_destructible,
                &mut world_state_game.level_grid.wall_destructible_count,
                column,
                row,
            );
        }
    }

    world_state_game.player = create_player_in_cell(
        START_CELL_OF_THE_PLAYER,
        start_of_the_player.bomb_limit,
        start_of_the_player.lives,
        player_max_speed_meters_per_second,
        player_size,
    );

    for cell in cells_of_the_enemies
        .iter()
        .take(usize::try_from(enemies_per_level).unwrap_or(0))
    {
        put_an_enemy_in_cell(
            &mut world_state_game.enemies,
            &mut world_state_game.enemy_count,
            EnemyKind::Slime,
            *cell,
            enemy_hits_to_die,
            enemy_max_speed_meters_per_second,
            enemy_size,
            necromancer_spawn_ticks,
        );
    }

    let wall_destructible_count = world_state_game.level_grid.wall_destructible_count;
    let walls_of_the_door = read_first(
        &world_state_game.level_grid.walls_destructible,
        wall_destructible_count,
    );
    let candidate_of_the_door = determine_candidate_based_on_generator(
        walls_of_the_door,
        |wall| wall.standing && !is_cell_in_square_of_start(wall.cell),
        &mut world_state_game.level_grid.random_state,
    );

    const CELL_OUTSIDE_THE_LEVEL: IVec2 = IVec2::new(-1, -1);
    let mut cell_of_the_door = CELL_OUTSIDE_THE_LEVEL;
    let mut door_under_a_destructible_wall = false;
    if let Some(candidate_of_the_door) = candidate_of_the_door {
        cell_of_the_door = read_at(
            &world_state_game.level_grid.walls_destructible,
            candidate_of_the_door,
        )
        .cell;
        door_under_a_destructible_wall = true;
    } else {
        let free_place = determine_free_cell_based_on_world(
            &mut world_state_game.level_grid,
            read_first(&world_state_game.bombs, world_state_game.bomb_count),
            read_first(&world_state_game.enemies, world_state_game.enemy_count),
        );
        if let Some(free_place) = free_place {
            put_a_destructible_wall_in_cell(
                &mut world_state_game.level_grid.walls_destructible,
                &mut world_state_game.level_grid.wall_destructible_count,
                free_place.x,
                free_place.y,
            );
            cell_of_the_door = free_place;
            door_under_a_destructible_wall = true;
        } else {
            tracing::warn!(
                "dimpact_chill_game | no cell is left for the door, the level has no door"
            );
        }
    }
    world_state_game.level_grid.door = Door::new(cell_of_the_door, false);

    let levels_after_the_start = level - level_at_the_start;
    let extra_enemies: [i32; ENEMY_KIND_COUNT] = [
        (levels_after_the_start + LEVELS_PER_EXTRA_SLIME - 1) / LEVELS_PER_EXTRA_SLIME,
        level / LEVELS_PER_SKELETON,
        level / LEVELS_PER_NECROMANCER,
        0,
    ];
    let mut every_enemy_is_put = true;
    for enemy_kind in ENEMY_KINDS {
        let count = *read_of_enemy_kind(&extra_enemies, enemy_kind);
        for _ in 0..count {
            let free_place = determine_free_cell_based_on_world(
                &mut world_state_game.level_grid,
                read_first(&world_state_game.bombs, world_state_game.bomb_count),
                read_first(&world_state_game.enemies, world_state_game.enemy_count),
            );
            let Some(cell_of_the_enemy) = free_place else {
                tracing::warn!(
                    "dimpact_chill_game | no free cell is left for a {enemy_kind:?}, the level has one enemy less"
                );
                every_enemy_is_put = false;
                continue;
            };

            put_an_enemy_in_cell(
                &mut world_state_game.enemies,
                &mut world_state_game.enemy_count,
                enemy_kind,
                cell_of_the_enemy,
                enemy_hits_to_die,
                enemy_max_speed_meters_per_second,
                enemy_size,
                necromancer_spawn_ticks,
            );
        }
    }

    let mut every_pickup_is_hidden = true;
    for pickup_kind in PICKUP_KINDS {
        /// How many pickups of each kind a level hides.
        const PICKUPS_PER_LEVEL: [i32; PICKUP_KIND_COUNT] = [2, 1];
        let count = *read_of_pickup_kind(&PICKUPS_PER_LEVEL, pickup_kind);
        for _ in 0..count {
            let level_grid = &mut world_state_game.level_grid;
            let walls = read_first(
                &level_grid.walls_destructible,
                level_grid.wall_destructible_count,
            );
            let pickups = read_first(&level_grid.pickups, level_grid.pickup_count);
            let cell_of_the_door = level_grid.door.cell;
            let Some(one_of_the_candidates) = determine_candidate_based_on_generator(
                walls,
                |wall| {
                    wall.standing
                        && wall.cell != cell_of_the_door
                        && !pickups.iter().any(|pickup| pickup.cell == wall.cell)
                },
                &mut level_grid.random_state,
            ) else {
                tracing::warn!(
                    "dimpact_chill_game | no destructible wall is left to hide a {pickup_kind:?} pickup under, the level has one pickup less"
                );
                every_pickup_is_hidden = false;
                continue;
            };

            let pickup = Pickup::new(
                pickup_kind,
                read_at(&level_grid.walls_destructible, one_of_the_candidates).cell,
                false,
            );
            write_at(&mut level_grid.pickups, level_grid.pickup_count, pickup);
            level_grid.pickup_count += 1;
        }
    }

    world_state_game.enemies_alive =
        i32::try_from(world_state_game.enemy_count).unwrap_or(i32::MAX);

    door_under_a_destructible_wall && every_enemy_is_put && every_pickup_is_hidden
}

/// Returns the first values of a list up to a count, or no values when the list is shorter.
#[must_use]
fn read_first<T>(values: &[T], count: usize) -> &[T] {
    values.get(..count).unwrap_or(&[])
}

/// Returns the value at an index of a list, or the default value past its end.
#[must_use]
fn read_at<T: Copy + Default>(values: &[T], index: usize) -> T {
    values.get(index).copied().unwrap_or_default()
}

/// Writes a value at an index of a list; past its end, the list stays as it is.
pub(crate) fn write_at<T>(values: &mut [T], index: usize, value: T) {
    if let Some(slot) = values.get_mut(index) {
        *slot = value;
    }
}

/// Writes what blocks the cell at an index of the cells of a level; past their end, the cells
/// stay as they are.
fn write_blocking_at(cells: &mut [LevelCell], index: usize, blocking: CellBlockingKind) {
    if let Some(cell) = cells.get_mut(index) {
        cell.blocking = blocking;
    }
}

/// Marks the cell at an index of the cells of a level as not walkable; past their end, the cells
/// stay as they are.
fn write_not_walkable_at(cells: &mut [LevelCell], index: usize) {
    if let Some(cell) = cells.get_mut(index) {
        cell.walkable = false;
    }
}

/// Returns the value between two values at a share, as `math.lerp` of Odin: `a*(1-t) + b*t`,
/// with a rounding after each operation as Odin computes it.
#[expect(
    clippy::suboptimal_flops,
    reason = "Odin rounds the products and the sum one by one, a fused multiply-add rounds once"
)]
#[must_use]
fn calculate_lerp(a: f32, b: f32, t: f32) -> f32 {
    a * (1.0 - t) + b * t
}

/// Returns the angle between two angles at a share, the shortest way around the circle, as
/// `math.angle_lerp` of Odin: `a + angle_diff(a, b) * t`.
#[expect(
    clippy::suboptimal_flops,
    reason = "Odin rounds the product and the sum one by one, a fused multiply-add rounds once"
)]
#[must_use]
fn calculate_angle_lerp(a: f32, b: f32, t: f32) -> f32 {
    let distance = wrap_angle(b - a, TAU);
    let difference = wrap_angle(distance * 2.0, TAU) - distance;

    a + difference * t
}

/// Returns a value wrapped into the range from 0 to a period, as `math.wrap` of Odin: a value
/// that lands on the period after the wrap becomes 0.
#[expect(
    clippy::float_cmp,
    reason = "math.wrap of Odin compares the wrapped value with the period exactly"
)]
#[must_use]
fn wrap_angle(x: f32, y: f32) -> f32 {
    let mut remainder = x % y;
    if remainder < 0.0 {
        remainder += y;
    }

    if remainder == y {
        return 0.0;
    }

    remainder
}

#[cfg(test)]
#[path = "scene_game_integration_tests.rs"]
mod integration_tests;

#[cfg(test)]
#[path = "scene_game_scene_tests.rs"]
mod scene_tests;

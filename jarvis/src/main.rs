//! jarvis: the asset tool of the fenrir games.
//!
//! While it runs, jarvis watches the sprites and the shaders of every game. When a source
//! changes, it lays out the atlases of the game and writes their Rust source, checks the WGSL
//! shaders and writes the pack of the game. Its window shows the jobs and the log.

mod check_atlas_should_be_rebuilt;
mod core_graphics;
mod core_input;
mod core_input_frame;
mod core_logging;
mod core_rendering;
mod file_handling;
mod shader_build;
mod shaders;
mod window_and_graphics;

#[cfg(test)]
mod tests;

use std::fs::File;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use fenrir_utils::asset_management::{
    AssetToPack, PACK_FILE_EXTENSION, SHADER_BINARY_EXTENSION, try_write_pack,
};
use fenrir_utils::file_helpers::{
    LOG_FILE_EXTENSION, PATH_SEPARATORS, copy_file, delete_tree_directory, format_name_log_file,
    is_path_present, make_directory, read_directory_program, remove_old_log_files,
    try_save_bytes_to_file,
};
use fenrir_utils::graphics::{Gpu, NO_TINT_COLOR};
use fenrir_utils::math::get_world_to_screen_2d;
use fenrir_utils::physics::{FRAMES_PER_SECOND, NANOSECONDS_PER_SECOND};
use fenrir_utils::types::{Camera2D, FColor};
use glam::IVec2;
use serde_json::Value;
use tracing::Level;
use wgpu::naga;
use winit::event_loop::EventLoop;
use winit::window::Window;

use crate::check_atlas_should_be_rebuilt::{
    SPRITE_DATA_EXTENSION, SPRITE_SHEET_EXTENSION, SPRITE_SOURCE_EXTENSION,
    calculate_integer_of_key, determine_atlas_source_text_based_on_sprites,
    determine_atlas_sprite_kind_name_based_on_sprite_name, determine_order_based_on_before,
    determine_rust_name_based_on_kind_name, find_name_of_sprite_in_two_atlases,
    is_left_frame_before_right_frame, is_left_sprite_before_right_sprite,
};
use crate::core_input::{Input, InputCommand};
use crate::core_input_frame::{WindowEvents, get_input_from_player};
use crate::core_logging::{
    CLOCK_FORMAT, DATE_FORMAT, LoggerOfContext, SCREEN_LINE_LENGTH_MAX, SCREEN_LINE_MAX,
    calculate_index_of_screen_line, determine_date_and_clock_text_based_on_moment,
    lock_or_take_over, set_logger_of_context,
};
use crate::core_rendering::{
    calculate_place_of_picture_at_top, copy_rows_of_pixels, draw_picture_at_top,
    load_picture_and_convert_it_to_pixel_format, render_frame, try_save_picture_as_png,
};
use crate::file_handling::{
    determine_fault_of_file_in_sprite_directory, find_root_of_repository,
    list_entries_of_directory, load_bytes_of_file, read_modified_time_of_file_in_nanoseconds,
};
use crate::shader_build::{
    COMPUTE_SHADER_SUFFIX, FRAGMENT_SAMPLER_COUNT, FRAGMENT_SHADER_SUFFIX, SHADER_SOURCE_EXTENSION,
    UNIFORM_BLOCK_REGISTER, VERTEX_SHADER_SUFFIX, build_shader_when_it_is_out_of_date,
    determine_rebuild_based_on_stamps, is_io_node_a_shader_source, is_output_older_than_source,
};
use crate::window_and_graphics::{PICTURE_FILE, create_window_and_graphics};

/// The directory of the project of jarvis in the repository.
pub(crate) const SOURCE_DIRECTORY: &str = "jarvis";
/// The stamp of sources whose directory could not be listed.
pub(crate) const STAMP_OF_UNLISTED_SOURCES: i64 = -1;
/// The title of the window, which also names the log files.
pub(crate) const WINDOW_TITLE: &str = "jarvis";

/// One frame of a sprite: where it lies in the sheet of the sprite and in the atlas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Frame {
    /// The index of the frame in the animation of the sprite.
    pub(crate) index: usize,
    /// The left edge in the sheet.
    pub(crate) source_x: usize,
    /// The top edge in the sheet.
    pub(crate) source_y: usize,
    /// The width.
    pub(crate) width: usize,
    /// The height.
    pub(crate) height: usize,
    /// The left edge in the atlas.
    pub(crate) atlas_x: usize,
}

#[expect(
    clippy::too_many_lines,
    reason = "the loop of jarvis stays in main, as in the Odin code"
)]
fn main() -> ExitCode {
    let directory_of_the_program = read_directory_program();

    let logging_state = Arc::new(Mutex::new(LoggingState {
        log_file: None,
        log_level_lowest: Level::DEBUG,
    }));

    let mut logger_of_the_context = None;

    let mut name_of_the_log_file = String::new();
    let mut open_error_of_the_log_file = None;

    let winit_started = start_logging_and_winit(
        &mut logger_of_the_context,
        &logging_state,
        directory_of_the_program.as_deref(),
        &mut name_of_the_log_file,
        &mut open_error_of_the_log_file,
    );

    set_logger_of_context(
        &mut logger_of_the_context,
        Logger::AppendLineToLogFile(Arc::clone(&logging_state)),
    );

    let Some(mut event_loop) = winit_started else {
        tracing::error!("jarvis | jarvis could not be set up");
        return ExitCode::FAILURE;
    };

    let Some(directory_of_the_program) = directory_of_the_program else {
        tracing::error!(
            "jarvis | the directory of the program was not read, the log file stands in the working directory and jarvis is stopping"
        );
        return ExitCode::FAILURE;
    };

    let screen_logger_state = Arc::new(Mutex::new(ScreenLoggerState::new()));

    let screen_logger = create_screen_logger(
        &screen_logger_state,
        Logger::AppendLineToLogFile(Arc::clone(&logging_state)),
    );

    set_logger_of_context(&mut logger_of_the_context, screen_logger);

    if let Some(open_error_of_the_log_file) = &open_error_of_the_log_file {
        tracing::warn!(
            "jarvis | opening the log file {name_of_the_log_file} failed: {open_error_of_the_log_file}"
        );
    }

    tracing::debug!("{WINDOW_TITLE} | {WINDOW_TITLE} has started");

    const REPOSITORY_ROOT_MARKER: &str = "jarvis/src/main.rs";
    let root_of_the_repository = find_root_of_repository(
        &directory_of_the_program,
        REPOSITORY_ROOT_MARKER,
        PATH_SEPARATORS,
    );
    if let Some(root_of_the_repository) = &root_of_the_repository {
        tracing::debug!("jarvis | the root of the repository is {root_of_the_repository}");
    }

    let shader_directory_of_the_program = format!("{directory_of_the_program}/shaders");

    let shaders_were_built = try_load_build_and_save_shaders(
        root_of_the_repository.as_deref(),
        &shader_directory_of_the_program,
    );
    let picture_was_copied =
        try_copy_picture_of_jarvis(root_of_the_repository.as_deref(), &directory_of_the_program);
    if !shaders_were_built || !picture_was_copied {
        tracing::error!("jarvis | jarvis could not be set up");
        return ExitCode::FAILURE;
    }

    tracing::debug!("jarvis | starting jarvis");

    tracing::debug!("jarvis | the operating system is {}", std::env::consts::OS);

    let mut window_events = WindowEvents::default();

    const PROJECTION_SIZE: IVec2 = IVec2::new(1920, 1080);
    let Some((mut render_configuration_created, mut renderer)) = create_window_and_graphics(
        &mut event_loop,
        &mut window_events,
        PROJECTION_SIZE,
        &directory_of_the_program,
        &shader_directory_of_the_program,
    ) else {
        tracing::error!("jarvis | jarvis could not be set up");
        return ExitCode::FAILURE;
    };

    let mut interface_started = Some(start_interface(
        &render_configuration_created.window,
        &render_configuration_created.gpu_device,
        &render_configuration_created.surface_configuration,
    ));

    tracing::debug!("jarvis | jarvis is running");

    const GAME_DIRECTORY_PREFIX: &str = "game_";
    let mut games = [
        describe_game_of_name("pong", GAME_DIRECTORY_PREFIX),
        describe_game_of_name("many_lights_demo", GAME_DIRECTORY_PREFIX),
        describe_game_of_name("dimpact_chill_game", GAME_DIRECTORY_PREFIX),
        describe_game_of_name("asteroid_syndicate", GAME_DIRECTORY_PREFIX),
    ];

    let sprite_data_extension = SPRITE_DATA_EXTENSION;
    let sprite_sheet_extension = SPRITE_SHEET_EXTENSION;
    let sprite_source_extension = SPRITE_SOURCE_EXTENSION;
    const PACK_ASSETS_DIRECTORY: &str = "assets";
    let assets_directory = PACK_ASSETS_DIRECTORY;
    let pack_file_extension = PACK_FILE_EXTENSION;
    let shader_source_extension = SHADER_SOURCE_EXTENSION;
    let shader_binary_extension = SHADER_BINARY_EXTENSION;
    let vertex_shader_suffix = VERTEX_SHADER_SUFFIX;
    let fragment_shader_suffix = FRAGMENT_SHADER_SUFFIX;
    let compute_shader_suffix = COMPUTE_SHADER_SUFFIX;
    let fragment_sampler_count = FRAGMENT_SAMPLER_COUNT;
    let uniform_block_register = UNIFORM_BLOCK_REGISTER;
    let no_tint_color = NO_TINT_COLOR;
    let date_format = DATE_FORMAT;
    let clock_format = CLOCK_FORMAT;

    let frame_ns =
        NANOSECONDS_PER_SECOND.unsigned_abs() / u64::from(FRAMES_PER_SECOND.unsigned_abs());
    let started_at = Instant::now();
    let mut ticks_ns = started_at;

    let mut last_atlas_check_ns: Option<Instant> = None;

    let mut frame_input = Input::new();

    loop {
        get_input_from_player(
            &mut frame_input,
            &mut event_loop,
            &mut window_events,
            &mut render_configuration_created,
            interface_started.as_mut(),
        );
        if frame_input
            .commands
            .contains(&InputCommand::RequestCloseWindow)
            || frame_input.commands.contains(&InputCommand::QuitRequested)
        {
            break;
        }

        if last_atlas_check_ns.is_none_or(|last_atlas_check_ns| {
            const ATLAS_CHECK_INTERVAL_NS: u64 = 2 * NANOSECONDS_PER_SECOND.unsigned_abs();
            last_atlas_check_ns.elapsed() >= Duration::from_nanos(ATLAS_CHECK_INTERVAL_NS)
        }) {
            const ATLAS_CHANNELS: usize = 4;
            const ATLAS_SOURCE_FILE: &str = "atlas_sprites_generated.rs";
            const GRAPHICS_DIRECTORY: &str = "assets/graphics";
            regenerate_atlas_when_its_sources_changed(
                &mut games,
                root_of_the_repository.as_deref(),
                GRAPHICS_DIRECTORY,
                ATLAS_SOURCE_FILE,
                sprite_data_extension,
                sprite_sheet_extension,
                sprite_source_extension,
                ATLAS_CHANNELS,
            );

            const SHADERS_DIRECTORY: &str = "shaders";
            const TEMP_DIRECTORY: &str = "temp";
            rebuild_pack_when_its_sources_changed(
                &mut games,
                &directory_of_the_program,
                root_of_the_repository.as_deref(),
                assets_directory,
                pack_file_extension,
                SHADERS_DIRECTORY,
                TEMP_DIRECTORY,
                shader_source_extension,
                shader_binary_extension,
                vertex_shader_suffix,
                fragment_shader_suffix,
                compute_shader_suffix,
                fragment_sampler_count,
                uniform_block_register,
            );

            last_atlas_check_ns = Some(Instant::now());
        }

        if !frame_input.window_minimized {
            const JOB_STATE_TEXTS: [&str; 4] = ["not run", "up to date", "rebuilt", "failed"];
            const JOB_TABLE_COLUMNS: [&str; 4] = ["game", "job", "state", "last created"];
            const JOB_TABLE_MARGIN: f32 = 10.0;
            const WHITE_COLOR: FColor = FColor {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 1.0,
            };
            build_frame_of_interface(
                render_configuration_created.projection_size,
                renderer.atlases.layer_size,
                interface_started.as_mut(),
                &render_configuration_created.window,
                &screen_logger_state,
                &games,
                &JOB_STATE_TEXTS,
                &JOB_TABLE_COLUMNS,
                JOB_TABLE_MARGIN,
                WHITE_COLOR,
                date_format,
                clock_format,
            );

            renderer.picture.waves.clear();
            draw_picture_at_top(
                &mut renderer.picture.waves,
                renderer.atlases.layer_size,
                render_configuration_created.projection_size,
                no_tint_color,
            );

            render_frame(
                &mut renderer,
                &render_configuration_created.gpu_device,
                &render_configuration_created.surface,
                &render_configuration_created.surface_configuration,
                render_configuration_created.projection,
                interface_started.as_mut(),
                started_at.elapsed().as_secs_f32(),
            );
        }

        if let Some(rest_of_the_frame) =
            Duration::from_nanos(frame_ns).checked_sub(ticks_ns.elapsed())
        {
            std::thread::sleep(rest_of_the_frame);
        }

        ticks_ns = Instant::now();
    }

    tracing::debug!("jarvis | stopping jarvis");

    stop_winit_and_logging(&mut logger_of_the_context, &logging_state);

    ExitCode::SUCCESS
}

impl Frame {
    /// Creates a frame.
    #[must_use]
    pub(crate) const fn new(
        index: usize,
        source_x: usize,
        source_y: usize,
        width: usize,
        height: usize,
        atlas_x: usize,
    ) -> Self {
        Self {
            index,
            source_x,
            source_y,
            width,
            height,
            atlas_x,
        }
    }
}

/// A game whose assets jarvis builds, the last runs of its jobs and what jarvis last logged of
/// its sources.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Game {
    /// The directory of the game in the repository.
    pub(crate) directory: String,
    /// The directory of the game that holds its Rust source.
    pub(crate) package_path: String,
    /// The name of the game, which also names its pack.
    pub(crate) package_name: String,
    /// The last run of the atlas job.
    pub(crate) atlas_job: JobRun,
    /// The last run of the pack job.
    pub(crate) pack_job: JobRun,
    /// The newest stamp of the sprites when the last atlas rebuild failed, or `None` when it did
    /// not fail.
    pub(crate) stamp_of_the_failed_atlas_rebuild: Option<i64>,
    /// The newest stamp of the shaders and assets when the last pack rebuild failed, or `None`
    /// when it did not fail.
    pub(crate) stamp_of_the_failed_pack_rebuild: Option<i64>,
    /// The stamp of the sources when a listing fault of the pack was last logged, or 0.
    pub(crate) stamp_of_the_logged_pack_listing_fault: i64,
    /// The stamp of the sprites when their warnings were last logged.
    pub(crate) stamp_of_the_logged_sprite_warnings: i64,
    /// The sprite warnings that were last logged.
    pub(crate) logged_sprite_warnings: Vec<String>,
}

impl Game {
    /// Creates a game whose jobs have not run yet.
    #[must_use]
    pub(crate) fn new(directory: String, package_path: String, package_name: String) -> Self {
        Self {
            directory,
            package_path,
            package_name,
            atlas_job: JobRun::default(),
            pack_job: JobRun::default(),
            stamp_of_the_failed_atlas_rebuild: None,
            stamp_of_the_failed_pack_rebuild: None,
            stamp_of_the_logged_pack_listing_fault: 0,
            stamp_of_the_logged_sprite_warnings: 0,
            logged_sprite_warnings: Vec::new(),
        }
    }
}

/// An entry of a directory.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct IONode {
    /// The name of the entry.
    pub(crate) name: String,
    /// Whether the entry is a directory.
    pub(crate) is_directory: bool,
}

impl IONode {
    /// Creates an entry of a directory.
    #[must_use]
    pub(crate) const fn new(name: String, is_directory: bool) -> Self {
        Self { name, is_directory }
    }
}

/// The interface of jarvis: egui on the window, which stands in for the imgui context.
pub(crate) struct Interface {
    /// The egui context.
    pub(crate) context: egui::Context,
    /// The window input of egui.
    pub(crate) state: egui_winit::State,
    /// The renderer of egui on the GPU.
    pub(crate) renderer: egui_wgpu::Renderer,
    /// What the interface draws in the next frame, as the draw data of imgui.
    pub(crate) draw_data: Option<InterfaceDrawData>,
}

/// What the interface draws in a frame, as the draw data of imgui.
pub(crate) struct InterfaceDrawData {
    /// The triangles of the interface.
    pub(crate) primitives: Vec<egui::ClippedPrimitive>,
    /// The textures the interface creates or changes before it draws.
    pub(crate) textures_set: Vec<(egui::TextureId, egui::epaint::ImageDelta)>,
    /// The textures the interface no longer uses after it draws.
    pub(crate) textures_free: Vec<egui::TextureId>,
    /// The scale of the window, in physical pixels per point of the interface.
    pub(crate) pixels_per_point: f32,
}

/// The last run of a job of a game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct JobRun {
    /// How the job ended.
    pub(crate) state: JobStateKind,
    /// When the output of the job was last written.
    pub(crate) last_created: SystemTime,
}

impl Default for JobRun {
    fn default() -> Self {
        Self::new(JobStateKind::NotRun, UNIX_EPOCH)
    }
}

impl JobRun {
    /// Creates a run of a job.
    #[must_use]
    pub(crate) const fn new(state: JobStateKind, last_created: SystemTime) -> Self {
        Self {
            state,
            last_created,
        }
    }
}

/// How a job ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum JobStateKind {
    /// The job has not run yet.
    #[default]
    NotRun,
    /// The output was newer than its sources.
    UpToDate,
    /// The output was written again.
    Rebuilt,
    /// The job failed.
    Failed,
}

/// A logger, as Odin's `log.Logger`: the procedure that takes the lines, with its data.
#[derive(Clone, Debug, Default)]
pub(crate) enum Logger {
    /// The empty logger, which takes no lines.
    #[default]
    Nil,
    /// `append_line_to_log_file` with the logging state.
    AppendLineToLogFile(Arc<Mutex<LoggingState>>),
    /// `pass_line_on_and_append_it_to_screen_log` with the state of the screen logger.
    PassLineOnAndAppendItToScreenLog(Arc<Mutex<ScreenLoggerState>>),
}

/// The log file and the lowest level it takes.
#[derive(Debug)]
pub(crate) struct LoggingState {
    /// The log file, or `None` when it could not be opened or is closed.
    pub(crate) log_file: Option<File>,
    /// The lowest level of the lines the log file takes.
    pub(crate) log_level_lowest: Level,
}

/// Whether an output is up to date, waits for its sources to change after a failed rebuild, or
/// is rebuilt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RebuildDecisionKind {
    /// The output is newer than its sources.
    UpToDate,
    /// The sources did not change since the last rebuild failed.
    SkipFailed,
    /// The output is rebuilt.
    Rebuild,
}

/// The lines of the log on the screen, a ring of the newest lines, and the logger it passes
/// every line on to.
#[derive(Clone, Debug)]
pub(crate) struct ScreenLoggerState {
    /// The logger every line is passed on to.
    pub(crate) logger_next: Logger,
    /// The format of the clock time a line starts with.
    pub(crate) clock_format: &'static str,
    /// How many lines the log holds.
    pub(crate) screen_line_count: usize,
    /// The index of the oldest line.
    pub(crate) screen_line_first: usize,
    /// Every line of the ring.
    pub(crate) screen_lines: Vec<ScreenLine>,
}

/// A line of the log on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ScreenLine {
    /// How many bytes of the line hold its text.
    pub(crate) length: usize,
    /// The level of the line.
    pub(crate) level: Level,
    /// The bytes of the line, with its clock time.
    pub(crate) bytes: [u8; SCREEN_LINE_LENGTH_MAX],
}

impl Default for ScreenLoggerState {
    fn default() -> Self {
        Self::new()
    }
}

impl ScreenLoggerState {
    /// Creates the log on the screen without lines, as the zero value of the Odin version.
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            logger_next: Logger::Nil,
            clock_format: "",
            screen_line_count: 0,
            screen_line_first: 0,
            screen_lines: vec![
                ScreenLine {
                    length: 0,
                    level: Level::DEBUG,
                    bytes: [0; SCREEN_LINE_LENGTH_MAX],
                };
                SCREEN_LINE_MAX
            ],
        }
    }
}

/// A sprite: its frames and the pixels of its sheet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Sprite {
    /// The atlas the sprite goes in.
    pub(crate) atlas: String,
    /// The name of the sprite.
    pub(crate) name: String,
    /// The frames of the sprite, by index.
    pub(crate) frames: Vec<Frame>,
    /// The RGBA bytes of the sheet, row after row.
    pub(crate) pixels: Vec<u8>,
    /// The width of the sheet.
    pub(crate) width: usize,
    /// The height of the sheet.
    pub(crate) height: usize,
}

impl Sprite {
    /// Creates a sprite.
    #[must_use]
    pub(crate) const fn new(
        atlas: String,
        name: String,
        frames: Vec<Frame>,
        pixels: Vec<u8>,
        width: usize,
        height: usize,
    ) -> Self {
        Self {
            atlas,
            name,
            frames,
            pixels,
            width,
            height,
        }
    }
}

/// A sprite directory: the atlas it is in and the name of its sprite.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SpriteDirectory {
    /// The atlas.
    pub(crate) atlas: String,
    /// The name of the sprite.
    pub(crate) name: String,
}

impl SpriteDirectory {
    /// Creates a sprite directory.
    #[must_use]
    pub(crate) const fn new(atlas: String, name: String) -> Self {
        Self { atlas, name }
    }
}

/// What is wrong with an entry of a sprite directory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SpriteFileFault {
    /// Nothing: the entry is a file of the sprite.
    None,
    /// The entry does not carry the name of its directory.
    NameIsNotTheDirectoryName,
    /// The entry is none of the three files of the sprite.
    FourthFile,
}

/// Builds the interface of a frame: the log below the picture and the table of the jobs.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the window egui reads its input from"
)]
pub(crate) fn build_frame_of_interface(
    projection_size: IVec2,
    atlas_size: IVec2,
    interface_started: Option<&mut Interface>,
    window: &Window,
    screen_logger_state: &Mutex<ScreenLoggerState>,
    games: &[Game],
    job_state_texts: &[&str],
    job_table_columns: &[&str],
    job_table_margin: f32,
    white_color: FColor,
    date_format: &str,
    clock_format: &str,
) {
    let Some(interface) = interface_started else {
        return;
    };

    let raw_input = interface.state.take_egui_input(window);
    let mut full_output = interface.context.run_pass(raw_input, |context| {
        show_screen_log_in_console(
            context,
            projection_size,
            atlas_size,
            screen_logger_state,
            white_color,
        );

        show_jobs_in_table(
            context,
            games,
            job_state_texts,
            job_table_columns,
            job_table_margin,
            date_format,
            clock_format,
        );
    });

    interface
        .state
        .handle_platform_output(window, full_output.platform_output);
    let primitives = interface
        .context
        .tessellate(full_output.shapes, full_output.pixels_per_point);
    let (mut textures_set, mut textures_free) = interface
        .draw_data
        .take()
        .map_or_default(|draw_data| (draw_data.textures_set, draw_data.textures_free));
    textures_set.extend(
        std::mem::take(&mut full_output.textures_delta.set)
            .into_iter()
            .flat_map(|(id, image_deltas)| {
                image_deltas
                    .into_iter()
                    .map(move |image_delta| (id, image_delta))
            }),
    );
    textures_free.extend(std::mem::take(&mut full_output.textures_delta.free));
    interface.draw_data = Some(InterfaceDrawData {
        primitives,
        textures_set,
        textures_free,
        pixels_per_point: full_output.pixels_per_point,
    });
}

/// Creates a frame from its index and the left edge, top edge, width and height of its
/// rectangle in the sheet.
#[must_use]
pub(crate) const fn build_the_frame(
    index_of_the_frame: usize,
    values_of_the_rectangle: [usize; 4],
) -> Frame {
    let [source_x, source_y, width, height] = values_of_the_rectangle;
    let atlas_x = 0;

    Frame::new(
        index_of_the_frame,
        source_x,
        source_y,
        width,
        height,
        atlas_x,
    )
}

/// Creates a sprite from its atlas, its name, its frames and its sheet.
#[must_use]
pub(crate) fn build_the_sprite(
    name_of_the_atlas: &str,
    name: &str,
    frames: Vec<Frame>,
    picture: Picture,
) -> Sprite {
    let name_of_the_sprite = name.to_owned();

    Sprite::new(
        name_of_the_atlas.to_owned(),
        name_of_the_sprite,
        frames,
        picture.pixels,
        picture.width,
        picture.height,
    )
}

/// Returns the color of a line of the log: red for errors, yellow for warnings and white for the
/// rest.
#[must_use]
pub(crate) fn calculate_color_of_log_level(level: Level, white_color: FColor) -> FColor {
    if level <= Level::ERROR {
        return FColor::new(1.0, 0.0, 0.0, 1.0);
    }

    if level <= Level::WARN {
        return FColor::new(1.0, 1.0, 0.0, 1.0);
    }

    white_color
}

/// Returns the index of a frame from its key in the JSON, the number after its last space, or 0
/// when the key holds no number there.
#[must_use]
pub(crate) fn calculate_index_of_frame(key: &str, path_of_the_data_file: &str) -> usize {
    if key.is_empty() {
        tracing::warn!(
            "jarvis | the key of a frame in {path_of_the_data_file} is empty, so the frame gets index 0"
        );
        return 0;
    }

    let name_of_the_frame = key.strip_suffix(SPRITE_SOURCE_EXTENSION).unwrap_or(key);

    let Some(last_index) = name_of_the_frame.rfind(' ') else {
        return 0;
    };

    let Some(int_index) = name_of_the_frame
        .get(last_index + 1..)
        .and_then(|digits| digits.parse().ok())
    else {
        return 0;
    };

    int_index
}

/// Writes the pack of a game when one of its shaders or assets is newer than the pack.
///
/// Returns whether the pack was written, or `None` when its sources could not be listed, a
/// rebuild failed or waits for its sources to change.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
#[expect(
    clippy::too_many_lines,
    reason = "the pack is written in one procedure, as in the Odin code"
)]
pub(crate) fn check_compile_and_write_pack(
    game: &mut Game,
    directory_of_the_program: &str,
    root_of_the_repository: Option<&str>,
    assets_directory: &str,
    pack_file_extension: &str,
    shaders_directory: &str,
    temp_directory: &str,
    shader_source_extension: &str,
    shader_binary_extension: &str,
    vertex_shader_suffix: &str,
    fragment_shader_suffix: &str,
    compute_shader_suffix: &str,
    fragment_sampler_count: usize,
    uniform_block_register: naga::ResourceBinding,
    result_modified_time_of_the_pack_written_ns: &mut i64,
) -> Option<bool> {
    let root_of_the_repository = root_of_the_repository?;

    let game_path = format!("{root_of_the_repository}/{}", game.directory);
    let assets_path = format!("{game_path}/{assets_directory}");
    let pack_path = format!("{assets_path}/{}{pack_file_extension}", game.package_name);
    let shader_source_path = format!("{game_path}/{shaders_directory}");

    let Some(shader_nodes) = list_entries_of_directory(&shader_source_path) else {
        let stamp_of_the_listing_fault = read_modified_time_of_file_in_nanoseconds(&game_path)
            .unwrap_or(STAMP_OF_UNLISTED_SOURCES);
        if stamp_of_the_listing_fault != game.stamp_of_the_logged_pack_listing_fault {
            tracing::warn!(
                "jarvis | reading the shader directory {shader_source_path} failed, the pack stays as it is"
            );
            game.stamp_of_the_logged_pack_listing_fault = stamp_of_the_listing_fault;
        }

        return None;
    };

    let mut names_of_the_shaders = Vec::new();
    for shader_node in &shader_nodes {
        if !is_io_node_a_shader_source(shader_node, shader_source_extension) {
            continue;
        }

        names_of_the_shaders.push(shader_node.name.clone());
    }

    let mut names_of_the_assets = Vec::new();
    let Some(asset_directory_nodes) = list_entries_of_directory(&assets_path) else {
        let stamp_of_the_listing_fault = read_modified_time_of_file_in_nanoseconds(&game_path)
            .unwrap_or(STAMP_OF_UNLISTED_SOURCES);
        if stamp_of_the_listing_fault != game.stamp_of_the_logged_pack_listing_fault {
            tracing::warn!(
                "jarvis | reading the asset directory {assets_path} failed, the pack stays as it is"
            );
            game.stamp_of_the_logged_pack_listing_fault = stamp_of_the_listing_fault;
        }

        return None;
    };

    let mut newest_ns = read_modified_time_of_file_in_nanoseconds(&shader_source_path)
        .unwrap_or(0)
        .max(read_modified_time_of_file_in_nanoseconds(&assets_path).unwrap_or(0));
    for asset_directory_node in &asset_directory_nodes {
        if !asset_directory_node.is_directory {
            continue;
        }

        let asset_directory_path = format!("{assets_path}/{}", asset_directory_node.name);
        newest_ns = newest_ns
            .max(read_modified_time_of_file_in_nanoseconds(&asset_directory_path).unwrap_or(0));
        let Some(asset_nodes) = list_entries_of_directory(&asset_directory_path) else {
            let stamp_of_the_listing_fault =
                read_modified_time_of_file_in_nanoseconds(&assets_path)
                    .unwrap_or(STAMP_OF_UNLISTED_SOURCES);
            if stamp_of_the_listing_fault != game.stamp_of_the_logged_pack_listing_fault {
                tracing::warn!(
                    "jarvis | reading the asset directory {asset_directory_path} failed, the pack stays as it is"
                );
                game.stamp_of_the_logged_pack_listing_fault = stamp_of_the_listing_fault;
            }

            return None;
        };

        for asset_node in &asset_nodes {
            if asset_node.is_directory {
                continue;
            }

            names_of_the_assets.push(format!("{}/{}", asset_directory_node.name, asset_node.name));
        }
    }

    game.stamp_of_the_logged_pack_listing_fault = 0;
    for name_of_the_shader in &names_of_the_shaders {
        let modified_time_ns = read_modified_time_of_file_in_nanoseconds(&format!(
            "{shader_source_path}/{name_of_the_shader}"
        ))
        .unwrap_or(0);
        newest_ns = newest_ns.max(modified_time_ns);
    }

    for name_of_the_asset in &names_of_the_assets {
        let modified_time_ns = read_modified_time_of_file_in_nanoseconds(&format!(
            "{assets_path}/{name_of_the_asset}"
        ))
        .unwrap_or(0);
        newest_ns = newest_ns.max(modified_time_ns);
    }

    let modified_time_of_the_pack_ns =
        read_modified_time_of_file_in_nanoseconds(&pack_path).unwrap_or(0);
    match determine_rebuild_based_on_stamps(
        newest_ns,
        modified_time_of_the_pack_ns,
        game.stamp_of_the_failed_pack_rebuild,
    ) {
        RebuildDecisionKind::UpToDate => {
            *result_modified_time_of_the_pack_written_ns = modified_time_of_the_pack_ns;
            return Some(false);
        }
        RebuildDecisionKind::SkipFailed => return None,
        RebuildDecisionKind::Rebuild => {}
    }

    game.stamp_of_the_failed_pack_rebuild = Some(newest_ns);
    tracing::debug!(
        "jarvis | pack create started | {}: {} shaders and {} assets",
        game.package_name,
        names_of_the_shaders.len(),
        names_of_the_assets.len()
    );

    let temp_path = format!("{directory_of_the_program}/{temp_directory}");
    let shader_output_path = format!("{temp_path}/{}/{shaders_directory}", game.directory);
    if !make_directory(&shader_output_path) {
        return None;
    }

    let write_the_pack = || -> Option<usize> {
        let mut entries_of_the_pack: Vec<(String, Vec<u8>)> =
            Vec::with_capacity(names_of_the_shaders.len() + names_of_the_assets.len());
        for name_of_the_shader in &names_of_the_shaders {
            let _shader_built = build_shader_when_it_is_out_of_date(
                name_of_the_shader,
                &shader_source_path,
                &shader_output_path,
                false,
                shader_source_extension,
                shader_binary_extension,
                vertex_shader_suffix,
                fragment_shader_suffix,
                compute_shader_suffix,
                fragment_sampler_count,
                uniform_block_register,
            )?;

            let name_of_the_binary = format!(
                "{}{shader_binary_extension}",
                name_of_the_shader
                    .strip_suffix(shader_source_extension)
                    .unwrap_or(name_of_the_shader)
            );
            let binary_path = format!("{shader_output_path}/{name_of_the_binary}");
            let bytes_of_the_binary = load_bytes_of_file(&binary_path)?;

            tracing::debug!(
                "jarvis | asset added to the pack | {}: {shaders_directory}/{name_of_the_binary}, {} bytes",
                game.package_name,
                bytes_of_the_binary.len()
            );
            entries_of_the_pack.push((
                format!("{shaders_directory}/{name_of_the_binary}"),
                bytes_of_the_binary,
            ));
        }

        for name_of_the_asset in &names_of_the_assets {
            let bytes_of_the_file =
                load_bytes_of_file(&format!("{assets_path}/{name_of_the_asset}"))?;

            tracing::debug!(
                "jarvis | asset added to the pack | {}: {name_of_the_asset}, {} bytes",
                game.package_name,
                bytes_of_the_file.len()
            );
            entries_of_the_pack.push((name_of_the_asset.clone(), bytes_of_the_file));
        }

        let assets_of_the_pack: Vec<AssetToPack<'_>> = entries_of_the_pack
            .iter()
            .map(|(name, content)| AssetToPack {
                name: name.as_str(),
                content: content.as_slice(),
            })
            .collect();
        if !try_write_pack(&pack_path, &assets_of_the_pack) {
            return None;
        }

        Some(entries_of_the_pack.len())
    };
    let count_of_the_names = write_the_pack();
    let _temp_directory_deleted = delete_tree_directory(&temp_path);
    let count_of_the_names = count_of_the_names?;

    tracing::debug!("jarvis | pack written | {pack_path} with {count_of_the_names} assets");
    *result_modified_time_of_the_pack_written_ns =
        read_modified_time_of_file_in_nanoseconds(&pack_path).unwrap_or(0);
    tracing::debug!("jarvis | pack create ended | {}", game.package_name);

    game.stamp_of_the_failed_pack_rebuild = None;
    Some(true)
}

/// Lays out the atlases of a game and writes them and their Rust source when one of their
/// sprites is newer than them.
///
/// Returns whether the atlases were written, or `None` when their sources could not be listed, a
/// rebuild failed or waits for its sources to change.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
#[expect(
    clippy::too_many_lines,
    reason = "the atlas is written in one procedure, as in the Odin code"
)]
#[expect(
    clippy::cognitive_complexity,
    reason = "the atlas is written in one procedure, as in the Odin code"
)]
pub(crate) fn check_read_pack_and_write_atlas(
    game: &mut Game,
    root_of_the_repository: Option<&str>,
    graphics_directory: &str,
    atlas_source_file: &str,
    sprite_data_extension: &str,
    sprite_sheet_extension: &str,
    sprite_source_extension: &str,
    atlas_channels: usize,
    result_modified_time_of_the_atlas_written_ns: &mut i64,
) -> Option<bool> {
    let root_of_the_repository = root_of_the_repository?;

    let game_path = format!("{root_of_the_repository}/{}", game.directory);

    let sprites_path = format!("{game_path}/{graphics_directory}/sprites");

    let sprites_path_is_present = is_path_present(&sprites_path);
    if sprites_path_is_present == Some(false) {
        return Some(false);
    }

    let mut names_of_the_atlases = Vec::new();
    let mut warnings_of_the_sprites = Vec::new();
    let mut complete_sprite_directories = Vec::new();
    let mut every_atlas_directory_was_listed = false;
    let result_of_read_newest_modified_time_of_sources_in_nanoseconds =
        read_newest_modified_time_of_sources_in_nanoseconds(
            &sprites_path,
            sprites_path_is_present.is_some(),
            sprite_data_extension,
            sprite_sheet_extension,
            sprite_source_extension,
            &mut names_of_the_atlases,
            &mut warnings_of_the_sprites,
            &mut complete_sprite_directories,
            &mut every_atlas_directory_was_listed,
        );

    let stamp_of_the_sprite_warnings =
        result_of_read_newest_modified_time_of_sources_in_nanoseconds
            .unwrap_or(STAMP_OF_UNLISTED_SOURCES);
    if stamp_of_the_sprite_warnings != game.stamp_of_the_logged_sprite_warnings {
        for warning_of_the_sprites in &warnings_of_the_sprites {
            if !game.logged_sprite_warnings.contains(warning_of_the_sprites) {
                tracing::warn!("{warning_of_the_sprites}");
            }
        }

        game.logged_sprite_warnings
            .clone_from(&warnings_of_the_sprites);

        game.stamp_of_the_logged_sprite_warnings = stamp_of_the_sprite_warnings;
    }

    let newest = result_of_read_newest_modified_time_of_sources_in_nanoseconds?;

    if names_of_the_atlases.is_empty() {
        return Some(false);
    }

    let source_path = format!("{game_path}/{}/{atlas_source_file}", game.package_path);
    let mut modified_time_of_the_file_in_nanoseconds_source_ns =
        read_modified_time_of_file_in_nanoseconds(&source_path).unwrap_or(0);
    let enum_path = format!("{game_path}/{}/atlas_generated.rs", game.package_path);
    let modified_time_of_the_file_in_nanoseconds_enum_ns =
        read_modified_time_of_file_in_nanoseconds(&enum_path).unwrap_or(0);
    modified_time_of_the_file_in_nanoseconds_source_ns =
        modified_time_of_the_file_in_nanoseconds_source_ns
            .min(modified_time_of_the_file_in_nanoseconds_enum_ns);
    let determine_path_of_the_atlas = |name_of_the_atlas: &str| {
        format!("{game_path}/{graphics_directory}/{name_of_the_atlas}{sprite_sheet_extension}")
    };
    let mut modified_time_of_the_file_in_nanoseconds_atlas_ns: i64 = 0;
    for (index_of_the_atlas, name_of_the_atlas) in names_of_the_atlases.iter().enumerate() {
        let modified_time_of_the_atlas = read_modified_time_of_file_in_nanoseconds(
            &determine_path_of_the_atlas(name_of_the_atlas),
        )
        .unwrap_or(0);
        if index_of_the_atlas == 0
            || modified_time_of_the_atlas < modified_time_of_the_file_in_nanoseconds_atlas_ns
        {
            modified_time_of_the_file_in_nanoseconds_atlas_ns = modified_time_of_the_atlas;
        }
    }
    match determine_rebuild_based_on_stamps(
        newest,
        modified_time_of_the_file_in_nanoseconds_atlas_ns
            .min(modified_time_of_the_file_in_nanoseconds_source_ns),
        game.stamp_of_the_failed_atlas_rebuild,
    ) {
        RebuildDecisionKind::UpToDate => {
            *result_modified_time_of_the_atlas_written_ns =
                modified_time_of_the_file_in_nanoseconds_atlas_ns;
            return Some(false);
        }
        RebuildDecisionKind::SkipFailed => return None,
        RebuildDecisionKind::Rebuild => {}
    }

    game.stamp_of_the_failed_atlas_rebuild = Some(newest);
    tracing::debug!("jarvis | atlas create started | {}", game.package_name);

    let mut sprites = list_sprites_and_read_their_frames_and_pictures(
        every_atlas_directory_was_listed,
        &complete_sprite_directories,
        &sprites_path,
        sprite_data_extension,
        sprite_sheet_extension,
        atlas_channels,
    )?;

    tracing::debug!(
        "jarvis | sprites read | {}: {} sprites",
        game.package_name,
        sprites.len()
    );

    let names_of_the_sprites: Vec<&str> =
        sprites.iter().map(|sprite| sprite.name.as_str()).collect();
    if let Some(name_of_the_sprite_in_two_atlases) =
        find_name_of_sprite_in_two_atlases(&names_of_the_sprites)
    {
        tracing::warn!(
            "jarvis | two atlases of {} hold a sprite named {name_of_the_sprite_in_two_atlases}, the atlas stays as it is",
            game.package_name
        );
        return None;
    }

    if sprites.is_empty() {
        tracing::warn!(
            "jarvis | the atlas directories of {} hold no sprite that could be read, the atlas stays as it is",
            game.package_name
        );
        return None;
    }

    for name_of_the_atlas in &names_of_the_atlases {
        let path_of_the_atlas = determine_path_of_the_atlas(name_of_the_atlas);
        let mut width = 0;
        let mut height = 0;
        for sprite in &mut sprites {
            if sprite.atlas != *name_of_the_atlas {
                continue;
            }

            for frame in &mut sprite.frames {
                if width > 0 {
                    const ATLAS_FRAME_PADDING: usize = 1;
                    width += ATLAS_FRAME_PADDING;
                }

                frame.atlas_x = width;
                width += frame.width;
                height = height.max(frame.height);
            }
        }

        if width == 0 || height == 0 {
            tracing::warn!(
                "jarvis | the layout of the atlas {name_of_the_atlas} of {} is {width} by {height}, the atlas stays as it is",
                game.package_name
            );
            return None;
        }

        tracing::debug!(
            "jarvis | atlas laid out | {}/{name_of_the_atlas}: {width} by {height}",
            game.package_name
        );

        let mut pixels = vec![0; width * height * atlas_channels];
        for sprite in &sprites {
            if sprite.atlas != *name_of_the_atlas {
                continue;
            }

            for frame in &sprite.frames {
                let columns = frame.width.min(sprite.width.saturating_sub(frame.source_x));
                for row in 0..frame.height {
                    let source_row = frame.source_y + row;
                    if source_row >= sprite.height {
                        continue;
                    }

                    let source = (source_row * sprite.width + frame.source_x) * atlas_channels;
                    let target = (row * width + frame.atlas_x) * atlas_channels;
                    let span = columns * atlas_channels;
                    if let (Some(source_pixels), Some(target_pixels)) = (
                        sprite.pixels.get(source..source + span),
                        pixels.get_mut(target..target + span),
                    ) {
                        target_pixels.copy_from_slice(source_pixels);
                    }
                }
            }
        }

        let surface = u32::try_from(width)
            .ok()
            .zip(u32::try_from(height).ok())
            .and_then(|(width, height)| image::RgbaImage::from_raw(width, height, pixels));
        let Some(surface) = surface else {
            tracing::warn!(
                "jarvis | the surface of the atlas picture {path_of_the_atlas} could not be made"
            );
            return None;
        };

        let picture_was_saved = try_save_picture_as_png(&path_of_the_atlas, &surface);
        if !picture_was_saved {
            return None;
        }

        tracing::debug!("jarvis | atlas picture written | {path_of_the_atlas}");
        *result_modified_time_of_the_atlas_written_ns =
            (*result_modified_time_of_the_atlas_written_ns)
                .max(read_modified_time_of_file_in_nanoseconds(&path_of_the_atlas).unwrap_or(0));
    }

    let names_of_the_atlases: Vec<&str> = names_of_the_atlases.iter().map(String::as_str).collect();
    if !try_write_enum_of_atlas_sprites_and_atlas_source(
        &enum_path,
        &source_path,
        &game.package_name,
        &names_of_the_atlases,
        &sprites,
    ) {
        return None;
    }
    tracing::debug!("jarvis | atlas source written | {source_path}");
    tracing::debug!("jarvis | atlas create ended | {}", game.package_name);

    game.stamp_of_the_failed_atlas_rebuild = None;
    Some(true)
}

/// Creates the logger that passes every line on to a logger and puts it in the log on the
/// screen.
#[must_use]
pub(crate) fn create_screen_logger(
    screen_logger_state: &Arc<Mutex<ScreenLoggerState>>,
    logger: Logger,
) -> Logger {
    let clock_format = CLOCK_FORMAT;

    put_next_logger_and_clock_format_in_screen_logger_state(
        screen_logger_state,
        logger,
        clock_format,
    );

    Logger::PassLineOnAndAppendItToScreenLog(Arc::clone(screen_logger_state))
}

/// Describes the game of a name, whose directory is the name after the prefix and whose Rust
/// source is in `src`.
#[must_use]
pub(crate) fn describe_game_of_name(name: &str, directory_prefix: &str) -> Game {
    Game::new(
        format!("{directory_prefix}{name}"),
        "src".to_owned(),
        name.to_owned(),
    )
}

/// Returns the Rust source that names the atlases of a game and the frames of their sprites.
///
/// A kind with one value is no enum: with one atlas the source holds no `AtlasKind` and no
/// `ATLAS_KINDS`, and with one sprite frame it holds no `AtlasSpriteKind` and no
/// `ATLAS_SPRITE_KINDS`.
#[must_use]
pub(crate) fn determine_text_of_enum_of_atlas_sprites(
    package_name: &str,
    names_of_the_atlases: &[&str],
    sprites: &[Sprite],
) -> String {
    let atlas_kinds: Vec<VariantOfEnum> = names_of_the_atlases
        .iter()
        .map(|name_of_the_atlas| VariantOfEnum {
            name: determine_rust_name_based_on_kind_name(&name_of_the_atlas.to_uppercase()),
            documentation: format!("The atlas `{name_of_the_atlas}`."),
        })
        .collect();
    let atlas_sprite_kinds: Vec<VariantOfEnum> = sprites
        .iter()
        .flat_map(|sprite| {
            sprite.frames.iter().map(|frame| VariantOfEnum {
                name: determine_rust_name_based_on_kind_name(
                    &determine_atlas_sprite_kind_name_based_on_sprite_name(
                        &sprite.name,
                        frame.index,
                    ),
                ),
                documentation: format!("Frame {} of the sprite `{}`.", frame.index, sprite.name),
            })
        })
        .collect();
    let names_of_the_atlas_kinds: Vec<String> =
        atlas_kinds.iter().map(|kind| kind.name.clone()).collect();
    let names_of_the_atlas_sprite_kinds: Vec<String> = atlas_sprite_kinds
        .iter()
        .map(|kind| kind.name.clone())
        .collect();
    let has_many_atlases = names_of_the_atlas_kinds.len() > 1;
    let has_many_frames = names_of_the_atlas_sprite_kinds.len() > 1;

    let (atlases, owner_of_the_frames) = if has_many_atlases {
        ("atlases", "they hold")
    } else {
        ("atlas", "it holds")
    };
    let header = match (has_many_atlases, has_many_frames) {
        (_, true) => format!(
            "//! The {atlases} of `{package_name}` and the sprite frames {owner_of_the_frames}, written by jarvis.\n"
        ),
        (true, false) => format!(
            "//! The atlases of `{package_name}`, written by jarvis: their one sprite frame needs no kind.\n"
        ),
        (false, false) => format!(
            "//! The atlas of `{package_name}` holds one sprite frame, so jarvis writes no kinds for it.\n"
        ),
    };
    let mut items = vec![header];
    if has_many_atlases {
        items.push(determine_text_of_enum_of_kinds(
            "/// The atlases of the game.\n",
            "AtlasKind",
            &atlas_kinds,
        ));
    }

    if has_many_frames {
        items.push(determine_text_of_enum_of_kinds(
            &format!("/// The sprite frames of the {atlases}.\n"),
            "AtlasSpriteKind",
            &atlas_sprite_kinds,
        ));
    }

    if has_many_atlases {
        items.push(format!(
            "/// Every atlas of the game, in the order of the enum.\n{}",
            determine_text_of_list_of_every_kind(
                "ATLAS_KINDS",
                "AtlasKind",
                &names_of_the_atlas_kinds,
            )
        ));
    }

    if has_many_frames {
        items.push(format!(
            "/// Every sprite frame of the {atlases}, in the order of the enum.\n{}",
            determine_text_of_list_of_every_kind(
                "ATLAS_SPRITE_KINDS",
                "AtlasSpriteKind",
                &names_of_the_atlas_sprite_kinds,
            )
        ));
    }

    items.join("\n")
}

/// A variant of an enum that jarvis writes: its name and the text of its doc comment.
#[derive(Clone, Debug)]
pub(crate) struct VariantOfEnum {
    /// The name of the variant in Rust.
    pub(crate) name: String,
    /// The text of the doc comment of the variant, without the `///`.
    pub(crate) documentation: String,
}

/// Returns the Rust source of an enum with its doc comment and a doc comment on every variant.
#[must_use]
fn determine_text_of_enum_of_kinds(
    documentation: &str,
    name_of_the_enum: &str,
    variants: &[VariantOfEnum],
) -> String {
    let mut parts = vec![
        documentation.to_owned(),
        "#[derive(Clone, Copy, Debug, PartialEq, Eq)]\n".to_owned(),
        format!("pub(crate) enum {name_of_the_enum} {{\n"),
    ];
    parts.extend(
        variants
            .iter()
            .map(|variant| format!("    /// {}\n    {},\n", variant.documentation, variant.name)),
    );
    parts.push("}\n".to_owned());

    parts.concat()
}

/// Returns the Rust source of a constant that lists every variant of an enum, laid out as rustfmt
/// lays it out: on one line when it fits, else the list on one line of its own after the `=` when
/// it fits there, else one variant per line.
#[must_use]
pub(crate) fn determine_text_of_list_of_every_kind(
    name_of_the_list: &str,
    name_of_the_enum: &str,
    names_of_the_variants: &[String],
) -> String {
    let head = format!(
        "pub(crate) const {name_of_the_list}: [{name_of_the_enum}; {}] = ",
        names_of_the_variants.len()
    );
    let items: Vec<String> = names_of_the_variants
        .iter()
        .map(|name_of_the_variant| format!("{name_of_the_enum}::{name_of_the_variant}"))
        .collect();
    let array_on_one_line = format!("[{}]", items.join(", "));
    let line = format!("{head}{array_on_one_line};");

    const ARRAY_WIDTH_MAX: usize = 60;
    const LINE_WIDTH_MAX: usize = 100;
    if array_on_one_line.len() <= ARRAY_WIDTH_MAX && line.len() <= LINE_WIDTH_MAX {
        return format!("{line}\n");
    }

    let line_after_the_head = format!("    {array_on_one_line};");
    if array_on_one_line.len() <= ARRAY_WIDTH_MAX && line_after_the_head.len() <= LINE_WIDTH_MAX {
        return format!("{}\n{line_after_the_head}\n", head.trim_end());
    }

    let mut parts = vec![format!("{head}[\n")];
    parts.extend(items.iter().map(|item| format!("    {item},\n")));
    parts.push("];\n".to_owned());

    parts.concat()
}

/// Returns whether a directory entry is the sheet or the frames of a sprite.
#[must_use]
pub(crate) fn is_io_node_a_sprite_source(
    io_node: &IONode,
    sprite_data_extension: &str,
    sprite_sheet_extension: &str,
) -> bool {
    !io_node.is_directory
        && (io_node.name.ends_with(sprite_data_extension)
            || io_node.name.ends_with(sprite_sheet_extension))
}

/// Reads the frames and the sheet of every complete sprite directory, sorted by atlas and name.
///
/// Returns `None` when an atlas directory could not be listed.
#[must_use]
pub(crate) fn list_sprites_and_read_their_frames_and_pictures(
    every_atlas_directory_was_listed: bool,
    complete_sprite_directories: &[SpriteDirectory],
    sprites_path: &str,
    sprite_data_extension: &str,
    sprite_sheet_extension: &str,
    atlas_channels: usize,
) -> Option<Vec<Sprite>> {
    let mut sprites = Vec::new();

    if !every_atlas_directory_was_listed {
        return None;
    }

    for sprite_directory in complete_sprite_directories {
        let name_of_the_atlas = &sprite_directory.atlas;
        let path = format!("{sprites_path}/{name_of_the_atlas}");
        let name = &sprite_directory.name;

        let json_path = format!("{path}/{name}/{name}{sprite_data_extension}");

        let Some(frames) = load_file_and_read_its_frames(&json_path) else {
            continue;
        };

        if frames.is_empty() {
            tracing::warn!(
                "jarvis | the JSON of {json_path} holds no frames, the sprite is left out of the atlas"
            );
            continue;
        }

        let picture_path = format!("{path}/{name}/{name}{sprite_sheet_extension}");

        let Some(picture) = load_image_and_convert_it_to_rgba(&picture_path, atlas_channels) else {
            continue;
        };

        let count_of_the_frames = frames.len();
        let (width_of_the_picture, height_of_the_picture) = (picture.width, picture.height);
        let sprite = build_the_sprite(name_of_the_atlas, name, frames, picture);

        sprites.push(sprite);
        tracing::debug!(
            "jarvis | sprite read | {name_of_the_atlas}/{name}: {count_of_the_frames} frames, {width_of_the_picture} by {height_of_the_picture}"
        );
    }

    sprites.sort_by(|sprite_left, sprite_right| {
        determine_order_based_on_before(
            sprite_left,
            sprite_right,
            is_left_sprite_before_right_sprite,
        )
    });

    Some(sprites)
}

/// Reads the frames of a sprite from its JSON file.
///
/// Returns `None` when the file could not be read, is empty or holds a frame that cannot be read.
#[must_use]
pub(crate) fn load_file_and_read_its_frames(path_of_the_data_file: &str) -> Option<Vec<Frame>> {
    let bytes_of_the_file = load_bytes_of_file(path_of_the_data_file)?;

    if bytes_of_the_file.is_empty() {
        tracing::warn!(
            "jarvis | {path_of_the_data_file} holds no bytes, the sprite is left out of the atlas"
        );
        return None;
    }

    let mut a_frame_could_not_be_read = false;
    let result_of_parse_json_and_read_its_frames = parse_json_and_read_its_frames(
        &bytes_of_the_file,
        path_of_the_data_file,
        &mut a_frame_could_not_be_read,
    );
    if a_frame_could_not_be_read {
        return None;
    }

    let Some(frames) = result_of_parse_json_and_read_its_frames else {
        tracing::warn!(
            "jarvis | the JSON of {path_of_the_data_file} holds no frames that can be read, the sprite is left out of the atlas"
        );
        return None;
    };

    Some(frames)
}

/// Loads the sheet of a sprite as RGBA bytes.
///
/// Returns `None` when the sheet could not be loaded.
#[must_use]
pub(crate) fn load_image_and_convert_it_to_rgba(
    path_of_the_picture: &str,
    atlas_channels: usize,
) -> Option<Picture> {
    let surface = load_picture_and_convert_it_to_pixel_format(path_of_the_picture)?;

    let width = usize::try_from(surface.width()).ok()?;
    let height = usize::try_from(surface.height()).ok()?;
    let pitch = width * atlas_channels;
    let mut pixels = vec![0; width * height * atlas_channels];

    copy_rows_of_pixels(
        &mut pixels,
        surface.as_raw(),
        width * atlas_channels,
        pitch,
        height,
    );

    Some(Picture::new(pixels, width, height))
}

/// Reads the frames of the `frames` object of the JSON of a sprite, sorted by index.
///
/// Returns `None` when the JSON holds no `frames` object or a frame cannot be read, which also
/// sets the flag.
#[must_use]
pub(crate) fn parse_json_and_read_its_frames(
    data: &[u8],
    path_of_the_data_file: &str,
    result_a_frame_could_not_be_read: &mut bool,
) -> Option<Vec<Frame>> {
    *result_a_frame_could_not_be_read = false;

    let value: Value = serde_json::from_slice(data).ok()?;

    let root_object = value.as_object()?;

    let entries = root_object.get("frames")?;

    let frames_object = entries.as_object()?;

    let mut frames = Vec::with_capacity(frames_object.len());

    for (key, entry) in frames_object {
        let Some(entry_object) = entry.as_object() else {
            tracing::warn!(
                "jarvis | the frame {key} in {path_of_the_data_file} is not an object, the sprite is left out of the atlas"
            );
            *result_a_frame_could_not_be_read = true;
            return None;
        };

        let Some(rect_value) = entry_object.get("frame") else {
            tracing::warn!(
                "jarvis | the frame {key} in {path_of_the_data_file} holds no frame rectangle, the sprite is left out of the atlas"
            );
            *result_a_frame_could_not_be_read = true;
            return None;
        };

        let Some(rect_object) = rect_value.as_object() else {
            tracing::warn!(
                "jarvis | the frame rectangle of the frame {key} in {path_of_the_data_file} is not an object, the sprite is left out of the atlas"
            );
            *result_a_frame_could_not_be_read = true;
            return None;
        };

        let index_of_the_frame = calculate_index_of_frame(key, path_of_the_data_file);

        let mut values_of_the_rectangle = [0; 4];

        const KEYS_OF_THE_RECTANGLE: [&str; 4] = ["x", "y", "w", "h"];
        for (key_of_the_rectangle, value_of_the_rectangle) in KEYS_OF_THE_RECTANGLE
            .iter()
            .zip(&mut values_of_the_rectangle)
        {
            let Some(value_of_the_key) =
                calculate_integer_of_key(rect_object, key_of_the_rectangle)
            else {
                tracing::warn!(
                    "jarvis | the {key_of_the_rectangle} of the frame {key} in {path_of_the_data_file} is missing or not a number, the sprite is left out of the atlas"
                );
                *result_a_frame_could_not_be_read = true;
                return None;
            };

            *value_of_the_rectangle = value_of_the_key;
        }

        let frame = build_the_frame(index_of_the_frame, values_of_the_rectangle);

        frames.push(frame);
    }

    frames.sort_by(|frame_left, frame_right| {
        determine_order_based_on_before(frame_left, frame_right, |left, right| {
            is_left_frame_before_right_frame(*left, *right)
        })
    });

    Some(frames)
}

/// Puts the log file and the lowest level it takes in the logging state. The lock of the state
/// ends when this returns, before the next line of the log takes it.
pub(crate) fn put_log_file_in_logging_state(
    logging_state: &Mutex<LoggingState>,
    log_file: File,
    log_level_lowest: Level,
) {
    let mut logging_state = lock_or_take_over(logging_state);
    logging_state.log_file = Some(log_file);

    logging_state.log_level_lowest = log_level_lowest;
}

/// Puts the logger every line is passed on to and the format of the clock time in the state of
/// the screen logger. The lock of the state ends when this returns.
pub(crate) fn put_next_logger_and_clock_format_in_screen_logger_state(
    screen_logger_state: &Mutex<ScreenLoggerState>,
    logger_next: Logger,
    clock_format: &'static str,
) {
    let mut screen_logger_state = lock_or_take_over(screen_logger_state);
    screen_logger_state.logger_next = logger_next;
    screen_logger_state.clock_format = clock_format;
}

/// Returns the newest stamp of the sprites directory, its atlas directories, its sprite
/// directories and the sheets and frames of the sprites, and lists the atlases, the warnings and
/// the complete sprite directories.
///
/// Returns `None` when the sprites directory could not be inspected or listed.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
#[expect(
    clippy::too_many_lines,
    reason = "the sources are read in one procedure, as in the Odin code"
)]
pub(crate) fn read_newest_modified_time_of_sources_in_nanoseconds(
    path: &str,
    sprites_path_is_inspected: bool,
    sprite_data_extension: &str,
    sprite_sheet_extension: &str,
    sprite_source_extension: &str,
    names_of_the_atlases: &mut Vec<String>,
    warnings_of_the_sprites: &mut Vec<String>,
    complete_sprite_directories: &mut Vec<SpriteDirectory>,
    result_every_atlas_directory_was_listed: &mut bool,
) -> Option<i64> {
    *result_every_atlas_directory_was_listed = true;

    if !sprites_path_is_inspected {
        warnings_of_the_sprites.push(format!(
            "jarvis | the sprites directory {path} could not be inspected, its changes are not seen"
        ));
        return None;
    }

    let Some(entries_of_the_sprites_directory) = list_entries_of_directory(path) else {
        warnings_of_the_sprites.push(format!(
            "jarvis | the sprites directory {path} could not be listed, its changes are not seen"
        ));
        return None;
    };

    let mut modified_time_of_the_file_in_nanoseconds_newest =
        read_modified_time_of_file_in_nanoseconds(path).unwrap_or(0);

    for io_node_atlas in &entries_of_the_sprites_directory {
        if !io_node_atlas.is_directory {
            warnings_of_the_sprites.push(format!(
                "jarvis | {} is a loose file in the sprites directory {path}, it is left out of the atlas",
                io_node_atlas.name
            ));
            continue;
        }

        names_of_the_atlases.push(io_node_atlas.name.clone());
        let atlas_directory = format!("{path}/{}", io_node_atlas.name);
        if let Some(modified_time_of_the_atlas_directory) =
            read_modified_time_of_file_in_nanoseconds(&atlas_directory)
            && modified_time_of_the_atlas_directory
                > modified_time_of_the_file_in_nanoseconds_newest
        {
            modified_time_of_the_file_in_nanoseconds_newest = modified_time_of_the_atlas_directory;
        }

        let Some(entries_of_the_atlas_directory) = list_entries_of_directory(&atlas_directory)
        else {
            warnings_of_the_sprites.push(format!(
                "jarvis | the atlas directory {atlas_directory} could not be listed, its changes are not seen"
            ));
            *result_every_atlas_directory_was_listed = false;
            continue;
        };

        let extensions_of_the_sprite_files = [
            sprite_source_extension,
            sprite_sheet_extension,
            sprite_data_extension,
        ];
        let mut the_atlas_directory_is_a_sprite_directory = false;
        for io_node_directory in &entries_of_the_atlas_directory {
            if determine_fault_of_file_in_sprite_directory(
                io_node_directory,
                &io_node_atlas.name,
                &extensions_of_the_sprite_files,
            ) == SpriteFileFault::None
            {
                the_atlas_directory_is_a_sprite_directory = true;
                break;
            }
        }

        if the_atlas_directory_is_a_sprite_directory {
            let _popped = names_of_the_atlases.pop();
            warnings_of_the_sprites.push(format!(
                "jarvis | {} is a sprite directory directly in the sprites directory {path}, it is left out of the atlas",
                io_node_atlas.name
            ));
            continue;
        }

        for io_node_directory in &entries_of_the_atlas_directory {
            if !io_node_directory.is_directory {
                warnings_of_the_sprites.push(format!(
                    "jarvis | {} is a loose file in the atlas directory {atlas_directory}, it is left out of the atlas",
                    io_node_directory.name
                ));
                continue;
            }

            let sprite_directory = format!("{atlas_directory}/{}", io_node_directory.name);
            if let Some(modified_time_of_the_file_in_nanoseconds_directory_stamp) =
                read_modified_time_of_file_in_nanoseconds(&sprite_directory)
                && modified_time_of_the_file_in_nanoseconds_directory_stamp
                    > modified_time_of_the_file_in_nanoseconds_newest
            {
                modified_time_of_the_file_in_nanoseconds_newest =
                    modified_time_of_the_file_in_nanoseconds_directory_stamp;
            }

            let Some(io_nodes_files) = list_entries_of_directory(&sprite_directory) else {
                warnings_of_the_sprites.push(format!(
                    "jarvis | the sprite directory {sprite_directory} could not be listed, its changes are not seen"
                ));
                continue;
            };

            let mut files_of_the_sprite =
                extensions_of_the_sprite_files.map(|extension| (extension, false));
            for io_node_file in &io_nodes_files {
                let fault_of_the_file = determine_fault_of_file_in_sprite_directory(
                    io_node_file,
                    &io_node_directory.name,
                    &extensions_of_the_sprite_files,
                );
                match fault_of_the_file {
                    SpriteFileFault::None => {
                        for (extension, file_of_the_sprite_is_present) in &mut files_of_the_sprite {
                            if io_node_file.name.ends_with(*extension) {
                                *file_of_the_sprite_is_present = true;
                            }
                        }
                    }
                    SpriteFileFault::NameIsNotTheDirectoryName => {
                        warnings_of_the_sprites.push(format!(
                            "jarvis | {} in the sprite directory {sprite_directory} does not carry the name of its directory",
                            io_node_file.name
                        ));
                    }
                    SpriteFileFault::FourthFile => {
                        warnings_of_the_sprites.push(format!(
                            "jarvis | {} in the sprite directory {sprite_directory} is a fourth file, a sprite directory holds only its {sprite_source_extension}, {sprite_sheet_extension} and {sprite_data_extension}",
                            io_node_file.name
                        ));
                    }
                }

                if !is_io_node_a_sprite_source(
                    io_node_file,
                    sprite_data_extension,
                    sprite_sheet_extension,
                ) {
                    continue;
                }

                if let Some(stamp) = read_modified_time_of_file_in_nanoseconds(&format!(
                    "{sprite_directory}/{}",
                    io_node_file.name
                )) && stamp > modified_time_of_the_file_in_nanoseconds_newest
                {
                    modified_time_of_the_file_in_nanoseconds_newest = stamp;
                }
            }

            let mut the_sprite_directory_is_complete = true;
            for (extension, file_of_the_sprite_is_present) in files_of_the_sprite {
                if file_of_the_sprite_is_present {
                    continue;
                }

                the_sprite_directory_is_complete = false;
                warnings_of_the_sprites.push(format!(
                    "jarvis | the sprite directory {sprite_directory} holds no {}{extension}",
                    io_node_directory.name
                ));
            }

            if the_sprite_directory_is_complete {
                complete_sprite_directories.push(SpriteDirectory::new(
                    io_node_atlas.name.clone(),
                    io_node_directory.name.clone(),
                ));
            }
        }
    }

    names_of_the_atlases.sort();

    Some(modified_time_of_the_file_in_nanoseconds_newest)
}

/// Writes the pack of every game whose shaders or assets changed, and records the run of the
/// job.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn rebuild_pack_when_its_sources_changed(
    games: &mut [Game],
    directory_of_the_program: &str,
    root_of_the_repository: Option<&str>,
    assets_directory: &str,
    pack_file_extension: &str,
    shaders_directory: &str,
    temp_directory: &str,
    shader_source_extension: &str,
    shader_binary_extension: &str,
    vertex_shader_suffix: &str,
    fragment_shader_suffix: &str,
    compute_shader_suffix: &str,
    fragment_sampler_count: usize,
    uniform_block_register: naga::ResourceBinding,
) {
    for game in games {
        let mut modified_time_of_the_pack_written_ns = 0;
        let result_of_check_compile_and_write_pack = check_compile_and_write_pack(
            game,
            directory_of_the_program,
            root_of_the_repository,
            assets_directory,
            pack_file_extension,
            shaders_directory,
            temp_directory,
            shader_source_extension,
            shader_binary_extension,
            vertex_shader_suffix,
            fragment_shader_suffix,
            compute_shader_suffix,
            fragment_sampler_count,
            uniform_block_register,
            &mut modified_time_of_the_pack_written_ns,
        );

        let state = match result_of_check_compile_and_write_pack {
            None => JobStateKind::Failed,
            Some(true) => JobStateKind::Rebuilt,
            Some(false) => JobStateKind::UpToDate,
        };

        game.pack_job = JobRun::new(
            state,
            UNIX_EPOCH
                + Duration::from_nanos(
                    u64::try_from(modified_time_of_the_pack_written_ns).unwrap_or(0),
                ),
        );
    }
}

/// Lays out the atlases of every game whose sprites changed, and records the run of the job.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn regenerate_atlas_when_its_sources_changed(
    games: &mut [Game],
    root_of_the_repository: Option<&str>,
    graphics_directory: &str,
    atlas_source_file: &str,
    sprite_data_extension: &str,
    sprite_sheet_extension: &str,
    sprite_source_extension: &str,
    atlas_channels: usize,
) {
    for game in games {
        let mut modified_time_of_the_atlas_written_ns = 0;
        let result_of_check_read_pack_and_write_atlas = check_read_pack_and_write_atlas(
            game,
            root_of_the_repository,
            graphics_directory,
            atlas_source_file,
            sprite_data_extension,
            sprite_sheet_extension,
            sprite_source_extension,
            atlas_channels,
            &mut modified_time_of_the_atlas_written_ns,
        );

        let state = match result_of_check_read_pack_and_write_atlas {
            None => JobStateKind::Failed,
            Some(true) => JobStateKind::Rebuilt,
            Some(false) => JobStateKind::UpToDate,
        };

        game.atlas_job = JobRun::new(
            state,
            UNIX_EPOCH
                + Duration::from_nanos(
                    u64::try_from(modified_time_of_the_atlas_written_ns).unwrap_or(0),
                ),
        );
    }
}

/// Shows a job of a game in a row of the table of the jobs.
pub(crate) fn show_job_in_a_row_of_table(
    ui: &mut egui::Ui,
    directory_of_the_game: &str,
    name_of_the_job: &str,
    job_run: JobRun,
    job_state_texts: &[&str],
    date_format: &str,
    clock_format: &str,
) {
    let _directory_label = ui.label(directory_of_the_game);
    let _job_label = ui.label(name_of_the_job);
    let _state_label = ui.label(
        job_state_texts
            .get(job_run.state as usize)
            .copied()
            .unwrap_or_default(),
    );
    if job_run.last_created != UNIX_EPOCH {
        let _created_label = ui.label(determine_date_and_clock_text_based_on_moment(
            job_run.last_created,
            date_format,
            clock_format,
        ));
    }

    ui.end_row();
}

/// Shows the jobs of every game in a table at the top right of the window.
pub(crate) fn show_jobs_in_table(
    context: &egui::Context,
    games: &[Game],
    job_state_texts: &[&str],
    job_table_columns: &[&str],
    job_table_margin: f32,
    date_format: &str,
    clock_format: &str,
) {
    let _response = egui::Window::new("jobs")
        .title_bar(false)
        .resizable(false)
        .movable(false)
        .collapsible(false)
        .anchor(
            egui::Align2::RIGHT_TOP,
            egui::vec2(-job_table_margin, job_table_margin),
        )
        .show(context, |ui| {
            let _table = egui::Grid::new("jobs of the games")
                .striped(true)
                .show(ui, |ui| {
                    for column in job_table_columns {
                        let _column_label = ui.strong(*column);
                    }

                    ui.end_row();

                    for game in games {
                        let jobs_of_the_game = [("atlas", game.atlas_job), ("pack", game.pack_job)];
                        for (name_of_the_job, job_run) in jobs_of_the_game {
                            show_job_in_a_row_of_table(
                                ui,
                                &game.directory,
                                name_of_the_job,
                                job_run,
                                job_state_texts,
                                date_format,
                                clock_format,
                            );
                        }
                    }
                });
        });
}

/// Shows the log in a console below the picture of jarvis, scrolled to its newest line.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the picture lies on whole pixels of the projection, as the Odin version placed it"
)]
pub(crate) fn show_screen_log_in_console(
    context: &egui::Context,
    projection_size: IVec2,
    atlas_size: IVec2,
    screen_logger_state: &Mutex<ScreenLoggerState>,
    white_color: FColor,
) {
    let display_size = context.content_rect().size();
    let mut top = 0.0;
    let frect = calculate_place_of_picture_at_top(projection_size, atlas_size);
    let picture_is_visible = frect.w > 0.0 && frect.h > 0.0;
    if picture_is_visible && display_size.y > 0.0 {
        let display_camera = Camera2D::new(
            IVec2::new(0, 0),
            display_size.y / projection_size.as_vec2().y,
        );
        let bottom_of_picture = get_world_to_screen_2d(
            IVec2::new(frect.x as i32, (frect.y + frect.h) as i32),
            display_camera,
        );
        top = bottom_of_picture.as_vec2().y;
    }

    let screen_logger_state = lock_or_take_over(screen_logger_state).clone();

    let _response = egui::Window::new("log")
        .title_bar(false)
        .resizable(false)
        .movable(false)
        .collapsible(false)
        .order(egui::Order::Background)
        .fixed_rect(egui::Rect::from_min_max(
            egui::pos2(0.0, top),
            egui::pos2(display_size.x, display_size.y.max(top)),
        ))
        .show(context, |ui| {
            let _scrolled = egui::ScrollArea::both()
                .auto_shrink([false, false])
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    for place_from_the_oldest in 0..screen_logger_state.screen_line_count {
                        let index_of_the_screen_line = calculate_index_of_screen_line(
                            place_from_the_oldest,
                            screen_logger_state.screen_line_first,
                        );

                        let screen_line = screen_logger_state
                            .screen_lines
                            .get(index_of_the_screen_line);

                        let color_of_the_log_level = calculate_color_of_log_level(
                            screen_line.map_or(Level::DEBUG, |screen_line| screen_line.level),
                            white_color,
                        );

                        let text = screen_line
                            .and_then(|screen_line| screen_line.bytes.get(..screen_line.length))
                            .map_or_default(String::from_utf8_lossy);
                        let _line_label = ui.colored_label(
                            egui::Rgba::from_rgba_unmultiplied(
                                color_of_the_log_level.r,
                                color_of_the_log_level.g,
                                color_of_the_log_level.b,
                                color_of_the_log_level.a,
                            ),
                            text,
                        );
                    }
                });
        });
}

/// Starts egui on the window with the font built into egui.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "a scale factor of a window is a small number that f32 holds"
)]
pub(crate) fn start_interface(
    window: &Window,
    gpu_device: &Gpu,
    surface_configuration: &wgpu::SurfaceConfiguration,
) -> Interface {
    let context = egui::Context::default();
    context.set_visuals(egui::Visuals::dark());

    const INTERFACE_FONT_SCALE: f32 = 1.5;
    context.set_zoom_factor(INTERFACE_FONT_SCALE);

    let max_texture_side =
        usize::try_from(gpu_device.device.limits().max_texture_dimension_2d).ok();
    let state = egui_winit::State::new(
        context.clone(),
        egui::ViewportId::ROOT,
        window,
        Some(window.scale_factor() as f32),
        window.theme(),
        max_texture_side,
    );
    let renderer = egui_wgpu::Renderer::new(
        &gpu_device.device,
        surface_configuration.format,
        egui_wgpu::RendererOptions::default(),
    );

    Interface {
        context,
        state,
        renderer,
        draw_data: None,
    }
}

/// Opens the log file, makes the program logger the logger of the context and removes the old
/// log files.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the logger of the context Odin kept in its context"
)]
pub(crate) fn start_logging_and_remove_old_log_files(
    logger_of_the_context: &mut LoggerOfContext,
    logging_state: &Arc<Mutex<LoggingState>>,
    directory_of_the_program: Option<&str>,
    title: &str,
    version: &str,
    log_file_extension: &str,
    result_name_of_the_log_file: &mut String,
    result_open_error_of_the_log_file: &mut Option<std::io::Error>,
) {
    let directory =
        directory_of_the_program.map_or_else(String::new, |directory| format!("{directory}/"));

    let created = SystemTime::now();

    *result_name_of_the_log_file =
        format_name_log_file(&directory, title, created, log_file_extension);

    let file = match File::create(&*result_name_of_the_log_file) {
        Ok(file) => file,
        Err(open_error) => {
            *result_open_error_of_the_log_file = Some(open_error);
            return;
        }
    };

    put_log_file_in_logging_state(logging_state, file, Level::DEBUG);

    set_logger_of_context(
        logger_of_the_context,
        Logger::AppendLineToLogFile(Arc::clone(logging_state)),
    );

    remove_old_log_files(
        &directory,
        title,
        result_name_of_the_log_file
            .get(directory.len()..)
            .unwrap_or_default(),
        log_file_extension,
    );

    if cfg!(debug_assertions) {
        tracing::debug!("{title}");
        tracing::debug!("{title} | version {version}");
        tracing::debug!(
            "jarvis | debug logging started at {}",
            determine_date_and_clock_text_based_on_moment(created, DATE_FORMAT, CLOCK_FORMAT)
        );
    }
}

/// Starts the log, passes the log of the crates jarvis uses on to it, and starts winit.
///
/// Returns the event loop of winit, or `None` when winit could not be started.
#[must_use]
pub(crate) fn start_logging_and_winit(
    logger_of_the_context: &mut LoggerOfContext,
    logging_state: &Arc<Mutex<LoggingState>>,
    directory_of_the_program: Option<&str>,
    result_name_of_the_log_file: &mut String,
    result_open_error_of_the_log_file: &mut Option<std::io::Error>,
) -> Option<EventLoop<()>> {
    let title = WINDOW_TITLE;

    const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
    let version = APP_VERSION;
    let log_file_extension = LOG_FILE_EXTENSION;

    start_logging_and_remove_old_log_files(
        logger_of_the_context,
        logging_state,
        directory_of_the_program,
        title,
        version,
        log_file_extension,
        result_name_of_the_log_file,
        result_open_error_of_the_log_file,
    );

    if let Err(log_tracer_error) = tracing_log::LogTracer::init() {
        tracing::warn!(
            "jarvis | the log of the crates is not passed on to jarvis: {log_tracer_error}"
        );
    }

    match EventLoop::new() {
        Ok(event_loop) => Some(event_loop),
        Err(event_loop_error) => {
            tracing::error!("jarvis | winit could not be started: {event_loop_error}");
            None
        }
    }
}

/// Writes the last line of the log.
pub(crate) fn stop_logging(
    logger_of_the_context: &mut LoggerOfContext,
    logging_state: &Arc<Mutex<LoggingState>>,
) {
    if lock_or_take_over(logging_state).log_file.is_some() {
        set_logger_of_context(
            logger_of_the_context,
            Logger::AppendLineToLogFile(Arc::clone(logging_state)),
        );
        tracing::debug!("jarvis | quit");

        set_logger_of_context(logger_of_the_context, Logger::Nil);
    }
}

/// Writes the rest of the log to its file and stops the log. Winit stops when its event loop goes
/// out of scope at the end of `main`.
pub(crate) fn stop_winit_and_logging(
    logger_of_the_context: &mut LoggerOfContext,
    logging_state: &Arc<Mutex<LoggingState>>,
) {
    set_logger_of_context(
        logger_of_the_context,
        Logger::AppendLineToLogFile(Arc::clone(logging_state)),
    );
    stop_logging(logger_of_the_context, logging_state);
}

/// Copies the picture of jarvis from the repository beside the program when the copy is older,
/// as the Odin build copied it.
///
/// Returns whether the picture beside the program is up to date.
#[must_use]
pub(crate) fn try_copy_picture_of_jarvis(
    root_of_the_repository: Option<&str>,
    directory_of_the_program: &str,
) -> bool {
    let Some(root_of_the_repository) = root_of_the_repository else {
        return true;
    };

    let source_path = format!("{root_of_the_repository}/{SOURCE_DIRECTORY}/assets/{PICTURE_FILE}");
    let copy_path = format!("{directory_of_the_program}/{PICTURE_FILE}");
    let modified_time_of_the_source_ns =
        read_modified_time_of_file_in_nanoseconds(&source_path).unwrap_or(0);
    let modified_time_of_the_copy_ns =
        read_modified_time_of_file_in_nanoseconds(&copy_path).unwrap_or(0);
    if !is_output_older_than_source(modified_time_of_the_source_ns, modified_time_of_the_copy_ns) {
        return true;
    }

    let directory_of_the_copy = copy_path
        .rsplit_once('/')
        .map_or(directory_of_the_program, |(directory, _)| directory);

    copy_file(&source_path, directory_of_the_copy)
}

/// Checks and writes the shaders of jarvis from the repository beside the program.
///
/// Returns whether every shader is up to date.
#[must_use]
pub(crate) fn try_load_build_and_save_shaders(
    root_of_the_repository: Option<&str>,
    output_directory: &str,
) -> bool {
    let project_directory = SOURCE_DIRECTORY;
    let shader_source_extension = SHADER_SOURCE_EXTENSION;
    let shader_binary_extension = SHADER_BINARY_EXTENSION;
    let vertex_shader_suffix = VERTEX_SHADER_SUFFIX;
    let fragment_shader_suffix = FRAGMENT_SHADER_SUFFIX;
    let compute_shader_suffix = COMPUTE_SHADER_SUFFIX;
    let fragment_sampler_count = FRAGMENT_SAMPLER_COUNT;
    let uniform_block_register = UNIFORM_BLOCK_REGISTER;

    let Some(root_of_the_repository) = root_of_the_repository else {
        return true;
    };

    let source_directory_of_the_shaders =
        format!("{root_of_the_repository}/{project_directory}/shaders");

    tracing::debug!("jarvis | shader build started | {source_directory_of_the_shaders}");

    let Some(io_nodes) = list_entries_of_directory(&source_directory_of_the_shaders) else {
        tracing::error!(
            "jarvis | reading the shader directory {source_directory_of_the_shaders} failed"
        );
        return false;
    };

    if !make_directory(output_directory) {
        return false;
    }

    let mut shaders_ok = 0;
    let mut shaders_not_ok = 0;
    for io_node in &io_nodes {
        if !is_io_node_a_shader_source(io_node, shader_source_extension) {
            continue;
        }

        let Some(out_of_date) = build_shader_when_it_is_out_of_date(
            &io_node.name,
            &source_directory_of_the_shaders,
            output_directory,
            true,
            shader_source_extension,
            shader_binary_extension,
            vertex_shader_suffix,
            fragment_shader_suffix,
            compute_shader_suffix,
            fragment_sampler_count,
            uniform_block_register,
        ) else {
            tracing::debug!("jarvis | shader build not ok | {}", io_node.name);
            shaders_not_ok += 1;
            continue;
        };

        if !out_of_date {
            continue;
        }

        tracing::debug!("jarvis | shader build ok | {}", io_node.name);
        shaders_ok += 1;
    }

    tracing::debug!("jarvis | shader build ended | {shaders_ok} ok, {shaders_not_ok} not ok");

    shaders_not_ok == 0
}

/// Writes the Rust source that names the atlases and the sprite frames, and the Rust source of
/// the files of the atlases and the places of the frames.
///
/// Returns whether both are written.
#[must_use]
pub(crate) fn try_write_enum_of_atlas_sprites_and_atlas_source(
    enum_path: &str,
    source_path: &str,
    package_name: &str,
    names_of_the_atlases: &[&str],
    sprites: &[Sprite],
) -> bool {
    let text_of_the_enum_of_atlas_sprites =
        determine_text_of_enum_of_atlas_sprites(package_name, names_of_the_atlases, sprites);

    let text_of_the_atlas_source =
        determine_atlas_source_text_based_on_sprites(package_name, names_of_the_atlases, sprites);

    let files = [
        (enum_path, text_of_the_enum_of_atlas_sprites),
        (source_path, text_of_the_atlas_source),
    ];
    for (path, text) in &files {
        if !try_save_bytes_to_file(path, text.as_bytes()) {
            return false;
        }
    }

    true
}

/// The pixels of a picture.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Picture {
    /// The RGBA bytes, row after row.
    pub(crate) pixels: Vec<u8>,
    /// The width.
    pub(crate) width: usize,
    /// The height.
    pub(crate) height: usize,
}

impl Picture {
    /// Creates a picture.
    #[must_use]
    pub(crate) const fn new(pixels: Vec<u8>, width: usize, height: usize) -> Self {
        Self {
            pixels,
            width,
            height,
        }
    }
}

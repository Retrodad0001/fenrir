//! The window, the GPU, the passes dimpact chill game draws with, the font pages and the look of
//! the screens.

use std::sync::Arc;

use fenrir_utils::asset_management::AtlasArray;
use fenrir_utils::graphics::{
    FRAME_FORMAT, Gpu, InstanceBuffer, QuadGeometry, SpriteInstance, create_instance_buffer,
};
use fenrir_utils::types::{Camera2D, FColor, FRect};
use glam::{IVec2, Mat4, Vec2};
use winit::window::Window;

use crate::core_entities::EnemyKind;
use crate::core_rendering::{FONT_COUNT, LOGO_MAX};
use crate::scene_game::{BOMB_MAX, ENEMY_MAX, PARTICLE_MAX, SceneGameLook};
use crate::scene_game_won::SceneGameWonLook;
use crate::scene_startup::{MenuChoice, SceneStartupLook};
use crate::shaders::{ShaderShakeVertex, ShaderSpriteVertex};
use crate::{MENU_CHOICE_KIND_COUNT, QUIT_CHOICE_KIND_COUNT};

/// The pass that draws the world into the frame texture.
#[derive(Debug)]
pub(crate) struct WorldPass {
    /// The GPU pipeline of the sprites, the `ptr_pipeline` of the Odin code.
    pub(crate) render_pipeline: Option<wgpu::RenderPipeline>,
    /// The uniform data of the pipeline.
    pub(crate) pipeline: SpritePipeline,
    /// The frame texture the world is drawn into.
    pub(crate) target: Option<wgpu::Texture>,
    /// The camera of the world.
    pub(crate) camera: Camera2D,
    /// The part of a pixel the camera lies between two whole pixels.
    pub(crate) camera_fraction: Vec2,
    /// The sprites of the frame.
    pub(crate) sprites: Vec<SpriteInstance>,
    /// The GPU buffer of the sprites.
    pub(crate) sprites_buffer: InstanceBuffer,
}

impl WorldPass {
    /// Creates the pass of the world.
    #[must_use]
    pub(crate) const fn new(
        render_pipeline: Option<wgpu::RenderPipeline>,
        pipeline: SpritePipeline,
        target: Option<wgpu::Texture>,
        camera: Camera2D,
        camera_fraction: Vec2,
        sprites: Vec<SpriteInstance>,
        sprites_buffer: InstanceBuffer,
    ) -> Self {
        Self {
            render_pipeline,
            pipeline,
            target,
            camera,
            camera_fraction,
            sprites,
            sprites_buffer,
        }
    }
}

/// The pass that draws the frame texture, shaken, into the final frame texture.
#[derive(Debug)]
pub(crate) struct PostPass {
    /// The GPU pipeline of the frames, the `ptr_pipeline` of the Odin code.
    pub(crate) render_pipeline: Option<wgpu::RenderPipeline>,
    /// The uniform data of the pipeline.
    pub(crate) pipeline: PostPipeline,
    /// The frames of the frame texture drawn this frame.
    pub(crate) frames: Vec<SpriteInstance>,
    /// The GPU buffer of the frames.
    pub(crate) frames_buffer: InstanceBuffer,
}

impl PostPass {
    /// Creates the pass of the frames.
    #[must_use]
    pub(crate) const fn new(
        render_pipeline: Option<wgpu::RenderPipeline>,
        pipeline: PostPipeline,
        frames: Vec<SpriteInstance>,
        frames_buffer: InstanceBuffer,
    ) -> Self {
        Self {
            render_pipeline,
            pipeline,
            frames,
            frames_buffer,
        }
    }
}

/// The pass that draws the colliders and the debug marks over the world in the final frame
/// texture.
#[derive(Debug)]
pub(crate) struct OverlayPass {
    /// The GPU pipeline of the sprites, the `ptr_pipeline` of the Odin code.
    pub(crate) render_pipeline: Option<wgpu::RenderPipeline>,
    /// The uniform data of the pipeline.
    pub(crate) pipeline: SpritePipeline,
    /// The camera of the overlay.
    pub(crate) camera: Camera2D,
    /// The part of a pixel the camera lies between two whole pixels.
    pub(crate) camera_fraction: Vec2,
    /// The sprites of the frame.
    pub(crate) sprites: Vec<SpriteInstance>,
    /// The GPU buffer of the sprites.
    pub(crate) sprites_buffer: InstanceBuffer,
}

impl OverlayPass {
    /// Creates the pass of the overlay.
    #[must_use]
    pub(crate) const fn new(
        render_pipeline: Option<wgpu::RenderPipeline>,
        pipeline: SpritePipeline,
        camera: Camera2D,
        camera_fraction: Vec2,
        sprites: Vec<SpriteInstance>,
        sprites_buffer: InstanceBuffer,
    ) -> Self {
        Self {
            render_pipeline,
            pipeline,
            camera,
            camera_fraction,
            sprites,
            sprites_buffer,
        }
    }
}

/// The pass that draws the text, the logo and the HUD in the final frame texture.
#[derive(Debug)]
pub(crate) struct UiPass {
    /// The GPU pipeline of the sprites, the `ptr_pipeline` of the Odin code.
    pub(crate) render_pipeline: Option<wgpu::RenderPipeline>,
    /// The uniform data of the pipeline.
    pub(crate) pipeline: SpritePipeline,
    /// The camera of the interface.
    pub(crate) camera: Camera2D,
    /// The sprites of the frame.
    pub(crate) sprites: Vec<SpriteInstance>,
    /// The GPU buffer of the sprites.
    pub(crate) sprites_buffer: InstanceBuffer,
}

impl UiPass {
    /// Creates the pass of the interface.
    #[must_use]
    pub(crate) const fn new(
        render_pipeline: Option<wgpu::RenderPipeline>,
        pipeline: SpritePipeline,
        camera: Camera2D,
        sprites: Vec<SpriteInstance>,
        sprites_buffer: InstanceBuffer,
    ) -> Self {
        Self {
            render_pipeline,
            pipeline,
            camera,
            sprites,
            sprites_buffer,
        }
    }
}

/// The GPU of the game: its own, or the one the tests share.
#[derive(Debug)]
pub(crate) enum GpuOfGame<'gpu> {
    /// The GPU the game started for its window.
    Owned(Box<Gpu>),
    /// The GPU the tests share, which the game borrows.
    Shared(&'gpu Gpu),
}

/// Returns the GPU of the game.
#[must_use]
pub(crate) fn read_gpu_of_game<'a>(gpu_of_game: &'a GpuOfGame<'_>) -> &'a Gpu {
    match gpu_of_game {
        GpuOfGame::Owned(gpu) => gpu,
        GpuOfGame::Shared(gpu) => gpu,
    }
}

/// The surface of the window, how it is configured, and what copies the final frame onto it.
#[derive(Debug)]
pub(crate) struct SurfaceOfWindow {
    /// The surface.
    pub(crate) surface: wgpu::Surface<'static>,
    /// How the surface is configured.
    pub(crate) configuration: wgpu::SurfaceConfiguration,
    /// Copies the final frame texture onto the texture of the surface.
    pub(crate) blitter: wgpu::util::TextureBlitter,
}

/// The window, the GPU, the fonts, the pictures of the layers and the look of the screens.
#[derive(Debug)]
pub(crate) struct RenderConfiguration<'gpu> {
    /// The look of the screens.
    pub(crate) screen_look: ScreenLook,
    /// The size of the projection in its own units.
    pub(crate) projection_size: IVec2,
    /// The format of the frame textures.
    pub(crate) frame_format: wgpu::TextureFormat,
    /// The format of the font pages.
    pub(crate) font_page_format: wgpu::TextureFormat,
    /// The width of a font page in texels.
    pub(crate) font_page_width: i32,
    /// The texels between two glyphs of a font page.
    pub(crate) font_page_padding: i32,
    /// The height of a line of text per height of the font.
    pub(crate) font_page_leading: f32,
    /// The fonts of the game and their font pages.
    pub(crate) fonts: [Font; FONT_COUNT],
    /// The window, or `None` when the game draws without one.
    pub(crate) window: Option<Arc<Window>>,
    /// The size in pixels the game draws at without a window, as the size of the window of a
    /// render test.
    pub(crate) window_size_without_window: IVec2,
    /// The GPU, or `None` before the graphics are set up.
    pub(crate) gpu_device: Option<GpuOfGame<'gpu>>,
    /// The surface of the window, or `None` without a window.
    pub(crate) surface: Option<SurfaceOfWindow>,
    /// The picture of the atlas, or `None` before it is loaded.
    pub(crate) atlas_surface: Option<image::RgbaImage>,
    /// The logos.
    pub(crate) logos: [Logo; LOGO_MAX],
    /// The matrix from the projection to the screen.
    pub(crate) projection: Mat4,
}

/// What a frame draws into: the commands of the frame, the texture of the window and the final
/// frame texture.
#[derive(Debug)]
pub(crate) struct FrameTargets {
    /// The commands of the frame.
    pub(crate) command_buffer: wgpu::CommandEncoder,
    /// The texture of the window the final frame is copied onto, or `None` without a window.
    pub(crate) swapchain_texture: Option<wgpu::SurfaceTexture>,
    /// The view of the final frame texture the passes draw into.
    pub(crate) output_texture: wgpu::TextureView,
}

impl FrameTargets {
    /// Creates the targets of a frame.
    #[must_use]
    pub(crate) const fn new(
        command_buffer: wgpu::CommandEncoder,
        swapchain_texture: Option<wgpu::SurfaceTexture>,
        output_texture: wgpu::TextureView,
    ) -> Self {
        Self {
            command_buffer,
            swapchain_texture,
            output_texture,
        }
    }
}

/// The kinds of the uniform blocks a frame pushes, one GPU buffer each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UniformSlotKind {
    /// The world pass.
    World,
    /// The post pass.
    Post,
    /// The overlay pass.
    Overlay,
    /// The ui pass.
    Ui,
}

/// The GPU buffer of a uniform block and its bind group.
#[derive(Debug)]
pub(crate) struct UniformSlot {
    /// The kind of the slot.
    pub(crate) kind: UniformSlotKind,
    /// The GPU buffer of the uniform block.
    pub(crate) buffer: wgpu::Buffer,
    /// The bind group of the buffer, at group 0.
    pub(crate) bind_group: wgpu::BindGroup,
}

/// The layouts and the bind groups the pipelines share, which SDL keeps inside its pipelines.
#[derive(Debug)]
pub(crate) struct BindingsOfRenderer {
    /// The layout of the texture array and its sampler of a fragment shader, at group 1.
    pub(crate) texture_bind_group_layout: wgpu::BindGroupLayout,
    /// The uniform slots.
    pub(crate) uniform_slots: Vec<UniformSlot>,
}

/// What dimpact chill game draws with.
#[derive(Debug)]
pub(crate) struct Renderer {
    /// The pass of the world.
    pub(crate) world: WorldPass,
    /// The pass of the frames.
    pub(crate) post: PostPass,
    /// The pass of the overlay.
    pub(crate) overlay: OverlayPass,
    /// The pass of the interface.
    pub(crate) ui: UiPass,
    /// The atlases, the font pages and the logos as the layers of one texture array.
    pub(crate) atlases: Option<AtlasArray>,
    /// The sampler of the atlases and the frame texture.
    pub(crate) sampler: Option<wgpu::Sampler>,
    /// The unit quad every sprite is drawn on.
    pub(crate) quad_geometry: Option<QuadGeometry>,
    /// The final frame texture: what every pass ends in, which the window shows and the tests
    /// read back.
    pub(crate) output_texture: Option<wgpu::Texture>,
    /// The size of the frame textures.
    pub(crate) frame_size: IVec2,
    /// The world of the last tick, to draw between the ticks.
    pub(crate) previous_tick: Option<PreviousTick>,
    /// The layouts and the bind groups, or `None` before the pipelines exist.
    pub(crate) bindings: Option<BindingsOfRenderer>,
}

impl Renderer {
    /// Creates a renderer.
    #[must_use]
    #[expect(
        clippy::too_many_arguments,
        clippy::large_types_passed_by_value,
        reason = "same parameters as the Odin procedure, which takes the previous tick by value"
    )]
    pub(crate) const fn new(
        world: WorldPass,
        post: PostPass,
        overlay: OverlayPass,
        ui: UiPass,
        atlases: Option<AtlasArray>,
        sampler: Option<wgpu::Sampler>,
        quad_geometry: Option<QuadGeometry>,
        output_texture: Option<wgpu::Texture>,
        frame_size: IVec2,
        previous_tick: Option<PreviousTick>,
    ) -> Self {
        Self {
            world,
            post,
            overlay,
            ui,
            atlases,
            sampler,
            quad_geometry,
            output_texture,
            frame_size,
            previous_tick,
            bindings: None,
        }
    }
}

/// Returns the size of every layer of the atlases, or zero before they exist.
#[must_use]
pub(crate) fn read_layer_size_of_atlases(atlases: Option<&AtlasArray>) -> IVec2 {
    atlases.map_or(IVec2::ZERO, |atlases| atlases.layer_size)
}

/// The glyphs of a font drawn at a resolution, and the picture of its page.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct FontPage {
    /// The picture of the page, or `None` before it is built.
    pub(crate) surface: Option<image::RgbaImage>,
    /// The height of a line of text in texels.
    pub(crate) line_height: f32,
    /// The texels of the page per unit of the projection.
    pub(crate) texels_per_unit: f32,
    /// The glyphs from the first to the last character of the font pages.
    pub(crate) glyphs: Vec<Glyph>,
}

impl FontPage {
    /// Creates a font page.
    ///
    /// # Panics
    ///
    /// Panics when the line height or the texels per unit are not greater than 0.
    #[must_use]
    pub(crate) fn new(
        surface: Option<image::RgbaImage>,
        line_height: f32,
        texels_per_unit: f32,
        glyphs: Vec<Glyph>,
    ) -> Self {
        assert!(
            line_height > 0.0 && texels_per_unit > 0.0,
            "the line height {line_height} and the texels per unit {texels_per_unit} of a font page are not both greater than 0"
        );

        Self {
            surface,
            line_height,
            texels_per_unit,
            glyphs,
        }
    }
}

/// Where the file of a font lies in the pack, the size it is drawn at, and whether it is drawn
/// at the resolution of the frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct FontDescription {
    /// The file of the font in the pack.
    pub(crate) path: &'static str,
    /// The size in units of the projection per em.
    pub(crate) size: f32,
    /// Whether the font page is built at the resolution of the frame.
    pub(crate) drawn_at_the_resolution_of_the_frame: bool,
}

impl FontDescription {
    /// Creates the description of a font.
    ///
    /// # Panics
    ///
    /// Panics when the size is not greater than 0.
    #[must_use]
    pub(crate) fn new(
        path: &'static str,
        size: f32,
        drawn_at_the_resolution_of_the_frame: bool,
    ) -> Self {
        assert!(
            size > 0.0,
            "the size of a font is {size}, which is not greater than 0"
        );

        Self {
            path,
            size,
            drawn_at_the_resolution_of_the_frame,
        }
    }
}

/// A font of the game: where its file lies and the size it is drawn at, and its font page.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Font {
    /// Where the file of the font lies in the pack and the size it is drawn at.
    pub(crate) description: FontDescription,
    /// The glyphs and the picture of the font, or `None` before the font pages are built.
    pub(crate) page: Option<FontPage>,
}

/// The index of a font, the `Font_Id` of the Odin code.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct FontId(pub(crate) usize);

/// A glyph of a font page.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Glyph {
    /// Where the glyph lies on its page.
    pub(crate) page: FRect,
    /// Where the glyph is drawn from the pen.
    pub(crate) offset: Vec2,
    /// How far the pen moves after the glyph.
    pub(crate) advance: f32,
}

impl Glyph {
    /// Creates a glyph.
    ///
    /// # Panics
    ///
    /// Panics when the advance is negative.
    #[must_use]
    pub(crate) fn new(page: FRect, offset: Vec2, advance: f32) -> Self {
        assert!(
            advance >= 0.0,
            "the advance of a glyph is {advance}, which is negative"
        );

        Self {
            page,
            offset,
            advance,
        }
    }
}

/// An answer of the quit question: the text of its button and where the button lies.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct QuitChoice {
    /// The text of the button.
    pub(crate) text: &'static str,
    /// Where the button lies, worked out from its text when the game is set up.
    pub(crate) place: FRect,
}

/// The look of the screens: the title, the colors, the menus and the texts of the buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ScreenLook {
    /// The title of the game.
    pub(crate) title: &'static str,
    /// Where the title lies.
    pub(crate) title_y: f32,
    /// The color of the title.
    pub(crate) title_color: FColor,
    /// The color behind everything.
    pub(crate) background_color: FColor,
    /// The distance between the menu items.
    pub(crate) menu_item_spacing: f32,
    /// The color of the marked menu item.
    pub(crate) marked_color: FColor,
    /// The color of the menu items that are not marked.
    pub(crate) unmarked_color: FColor,
    /// The answers of the quit question, one per quit choice in the order of the enum.
    pub(crate) quit_choices: [QuitChoice; QUIT_CHOICE_KIND_COUNT],
    /// The look of the startup scene.
    pub(crate) startup: SceneStartupLook,
    /// The look of the game won scene.
    pub(crate) game_won: SceneGameWonLook,
    /// The look of the game scene.
    pub(crate) game: SceneGameLook,
}

impl ScreenLook {
    /// Creates the look of the screens.
    #[must_use]
    #[expect(
        clippy::too_many_arguments,
        reason = "same parameters as the Odin procedure"
    )]
    pub(crate) const fn new(
        title: &'static str,
        title_y: f32,
        title_color: FColor,
        background_color: FColor,
        menu_item_spacing: f32,
        marked_color: FColor,
        unmarked_color: FColor,
        quit_choices: [QuitChoice; QUIT_CHOICE_KIND_COUNT],
        startup: SceneStartupLook,
        game_won: SceneGameWonLook,
        game: SceneGameLook,
    ) -> Self {
        Self {
            title,
            title_y,
            title_color,
            background_color,
            menu_item_spacing,
            marked_color,
            unmarked_color,
            quit_choices,
            startup,
            game_won,
            game,
        }
    }
}

/// The index of a logo, the `Logo_Id` of the Odin code.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct LogoId(pub(crate) usize);

/// The uniform data of the shaders of a sprite pipeline.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct SpritePipeline {
    /// The uniform block of the vertex shader.
    pub(crate) vertex_shader: ShaderSpriteVertex,
}

/// The uniform data of the shaders of the post pipeline.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct PostPipeline {
    /// The uniform block of the vertex shader.
    pub(crate) vertex_shader: ShaderShakeVertex,
}

/// A rectangle of an atlas drawn as nine pieces whose borders keep their size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct NPatchInfo {
    /// The rectangle of the atlas.
    pub(crate) source: FRect,
    /// The left border.
    pub(crate) left: i32,
    /// The top border.
    pub(crate) top: i32,
    /// The right border.
    pub(crate) right: i32,
    /// The bottom border.
    pub(crate) bottom: i32,
}

impl NPatchInfo {
    /// Creates an n-patch.
    ///
    /// # Panics
    ///
    /// Panics when a border is negative.
    #[must_use]
    pub(crate) fn new(source: FRect, left: i32, top: i32, right: i32, bottom: i32) -> Self {
        assert!(
            left >= 0 && top >= 0 && right >= 0 && bottom >= 0,
            "the borders {left}, {top}, {right} and {bottom} of an n-patch are not all 0 or more"
        );

        Self {
            source,
            left,
            top,
            right,
            bottom,
        }
    }
}

/// Returns the render configuration of dimpact chill game before its window and its GPU exist:
/// the look of the screens, the projection and the layout of the font pages.
#[must_use]
pub(crate) fn create_render_configuration_of_dimpact_chill_game<'gpu>(
    font_descriptions: [FontDescription; FONT_COUNT],
) -> RenderConfiguration<'gpu> {
    let title: &'static str = "DIMPACT RETRO CHILL GAME";
    let title_y: f32 = 40.0;
    let title_color = FColor::new(1.0, 1.0, 1.0, 1.0);
    let background_color = FColor::new(0.0, 0.0, 0.0, 1.0);
    let menu_choices: [MenuChoice; MENU_CHOICE_KIND_COUNT] = [
        MenuChoice {
            text: "start game",
            place: FRect::default(),
        },
        MenuChoice {
            text: "quit",
            place: FRect::default(),
        },
    ];
    let menu_item_spacing: f32 = 22.5;
    let marked_color = FColor::new(1.0, 0.85, 0.35, 1.0);
    let unmarked_color = FColor::new(1.0, 1.0, 1.0, 0.45);
    let hud_height: f32 = 16.0;
    let enemy_hit_color = FColor::new(0.941, 0.863, 0.118, 1.0);
    let next_level_button_text: &'static str = "next level";
    let restart_button_text: &'static str = "restart";
    let go_to_menu_button_text: &'static str = "go to menu";
    let quit_choices: [QuitChoice; QUIT_CHOICE_KIND_COUNT] = [
        QuitChoice {
            text: "YES",
            place: FRect::default(),
        },
        QuitChoice {
            text: "CONTINUE",
            place: FRect::default(),
        },
    ];

    let screen_look = ScreenLook::new(
        title,
        title_y,
        title_color,
        background_color,
        menu_item_spacing,
        marked_color,
        unmarked_color,
        quit_choices,
        SceneStartupLook::new(menu_choices),
        SceneGameWonLook::new(go_to_menu_button_text),
        SceneGameLook::new(
            hud_height,
            enemy_hit_color,
            next_level_button_text,
            restart_button_text,
        ),
    );

    RenderConfiguration {
        screen_look,
        projection_size: IVec2::new(320, 180),
        frame_format: FRAME_FORMAT,
        font_page_format: wgpu::TextureFormat::Rgba8Unorm,
        font_page_width: 512,
        font_page_padding: 1,
        font_page_leading: 1.15,
        fonts: font_descriptions.map(|description| Font {
            description,
            page: None,
        }),
        window: None,
        window_size_without_window: IVec2::ZERO,
        gpu_device: None,
        surface: None,
        atlas_surface: None,
        logos: Default::default(),
        projection: Mat4::ZERO,
    }
}

/// The world of the last tick, to draw between the ticks.
#[derive(Clone, Copy, Debug, PartialEq)]
#[expect(
    clippy::large_enum_variant,
    reason = "the previous tick is a union of its two structs by value, as in the Odin code"
)]
pub(crate) enum PreviousTick {
    /// A tick of the startup scene.
    OfStartup(PreviousTickOfStartup),
    /// A tick of the game scene.
    OfGame(PreviousTickOfGame),
}

/// The world of the last tick of the game scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PreviousTickOfGame {
    /// The level of the tick.
    pub(crate) level: i32,
    /// The ticks of the level at the tick.
    pub(crate) ticks_of_the_level: i32,
    /// The camera at the tick.
    pub(crate) camera: Camera2D,
    /// The bombs.
    pub(crate) bombs: [BombOfPreviousTick; BOMB_MAX],
    /// How many bombs there were.
    pub(crate) bomb_count: usize,
    /// Where the player was.
    pub(crate) player_corner: IVec2,
    /// The enemies.
    pub(crate) enemies: [EnemyOfPreviousTick; ENEMY_MAX],
    /// How many enemies there were.
    pub(crate) enemy_count: usize,
    /// The particles.
    pub(crate) particles: [ParticleOfPreviousTick; PARTICLE_MAX],
    /// How many particles there were.
    pub(crate) particle_count: usize,
}

/// A bomb of the last tick of the game scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct BombOfPreviousTick {
    /// The fuse of the bomb.
    pub(crate) fuse_tick: i32,
    /// Whether the bomb was lit.
    pub(crate) lit: bool,
}

/// An enemy of the last tick of the game scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct EnemyOfPreviousTick {
    /// Where the enemy was.
    pub(crate) corner: IVec2,
    /// The kind of the enemy.
    pub(crate) kind: EnemyKind,
    /// Whether the enemy was alive.
    pub(crate) alive: bool,
    /// The tick of the animation of the enemy.
    pub(crate) animation_tick: i32,
}

/// A particle of the last tick of the game scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ParticleOfPreviousTick {
    /// Where the particle was.
    pub(crate) place: IVec2,
    /// The angle of the particle.
    pub(crate) angle: i32,
    /// The ticks the particle still lived.
    pub(crate) ticks_left: i32,
    /// The ticks the particle lived in all.
    pub(crate) ticks_total: i32,
}

impl Default for PreviousTickOfGame {
    fn default() -> Self {
        Self {
            level: 0,
            ticks_of_the_level: 0,
            camera: Camera2D {
                corner: IVec2::ZERO,
                zoom_factor: 0.0,
            },
            bombs: [BombOfPreviousTick::default(); BOMB_MAX],
            bomb_count: 0,
            player_corner: IVec2::ZERO,
            enemies: [EnemyOfPreviousTick::default(); ENEMY_MAX],
            enemy_count: 0,
            particles: [ParticleOfPreviousTick::default(); PARTICLE_MAX],
            particle_count: 0,
        }
    }
}

/// The world of the last tick of the startup scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PreviousTickOfStartup {
    /// The tick of the parade.
    pub(crate) parade_tick: i32,
}

/// The picture and the size of a logo.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Logo {
    /// The picture of the logo, or `None` before it is loaded.
    pub(crate) surface: Option<image::RgbaImage>,
    /// The size of the logo.
    pub(crate) size: IVec2,
}

/// Returns the camera of the Odin zero value: at the origin and without zoom.
#[must_use]
pub(crate) const fn create_camera_of_zero_value() -> Camera2D {
    Camera2D {
        corner: IVec2::ZERO,
        zoom_factor: 0.0,
    }
}

impl Default for RenderConfiguration<'_> {
    fn default() -> Self {
        Self {
            screen_look: ScreenLook::default(),
            projection_size: IVec2::ZERO,
            frame_format: FRAME_FORMAT,
            font_page_format: wgpu::TextureFormat::Rgba8Unorm,
            font_page_width: 0,
            font_page_padding: 0,
            font_page_leading: 0.0,
            fonts: Default::default(),
            window: None,
            window_size_without_window: IVec2::ZERO,
            gpu_device: None,
            surface: None,
            atlas_surface: None,
            logos: Default::default(),
            projection: Mat4::ZERO,
        }
    }
}

impl Default for Renderer {
    fn default() -> Self {
        let empty_instance_buffer = || create_instance_buffer(wgpu::BufferUsages::VERTEX, "");

        Self::new(
            WorldPass::new(
                None,
                SpritePipeline::default(),
                None,
                create_camera_of_zero_value(),
                Vec2::ZERO,
                Vec::new(),
                empty_instance_buffer(),
            ),
            PostPass::new(
                None,
                PostPipeline::default(),
                Vec::new(),
                empty_instance_buffer(),
            ),
            OverlayPass::new(
                None,
                SpritePipeline::default(),
                create_camera_of_zero_value(),
                Vec2::ZERO,
                Vec::new(),
                empty_instance_buffer(),
            ),
            UiPass::new(
                None,
                SpritePipeline::default(),
                create_camera_of_zero_value(),
                Vec::new(),
                empty_instance_buffer(),
            ),
            None,
            None,
            None,
            None,
            IVec2::ZERO,
            None,
        )
    }
}

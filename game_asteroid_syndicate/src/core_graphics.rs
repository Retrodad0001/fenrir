//! The window, the GPU, the passes asteroid syndicate draws with, and the font page of the text.

use std::sync::Arc;

use fenrir_utils::asset_management::{AtlasArray, Pack, find_asset_in_pack};
use fenrir_utils::graphics::{
    FONT_GLYPH_COUNT, FONT_GLYPH_FIRST, Gpu, InstanceBuffer, QuadGeometry, SpriteInstance,
};
use fenrir_utils::types::{FColor, FRect};
use glam::{IVec2, Mat4, Vec2};
use swash::scale::{Render, ScaleContext, Source};
use swash::zeno::Format;
use winit::window::Window;

use crate::effect_analog::AnalogEffect;
use crate::shaders::{ShaderAnalogFragment, ShaderSpriteVertex};

/// The pass that draws the world into the frame texture.
#[derive(Debug)]
pub(crate) struct WorldPass {
    /// The GPU pipeline of the sprites.
    pub(crate) render_pipeline: Option<wgpu::RenderPipeline>,
    /// The uniform data of the pipeline.
    pub(crate) pipeline: SpritePipeline,
    /// The frame texture the world is drawn into.
    pub(crate) target: Option<wgpu::Texture>,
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
        sprites: Vec<SpriteInstance>,
        sprites_buffer: InstanceBuffer,
    ) -> Self {
        Self {
            render_pipeline,
            pipeline,
            target,
            sprites,
            sprites_buffer,
        }
    }
}

/// The pass that draws the text of the main menu.
#[derive(Debug)]
pub(crate) struct UiPass {
    /// The GPU pipeline of the glyphs.
    pub(crate) render_pipeline: Option<wgpu::RenderPipeline>,
    /// The uniform data of the pipeline.
    pub(crate) pipeline: SpritePipeline,
    /// The glyphs of the frame.
    pub(crate) glyphs: Vec<SpriteInstance>,
    /// The GPU buffer of the glyphs.
    pub(crate) glyphs_buffer: InstanceBuffer,
}

impl UiPass {
    /// Creates the pass of the text.
    #[must_use]
    pub(crate) const fn new(
        render_pipeline: Option<wgpu::RenderPipeline>,
        pipeline: SpritePipeline,
        glyphs: Vec<SpriteInstance>,
        glyphs_buffer: InstanceBuffer,
    ) -> Self {
        Self {
            render_pipeline,
            pipeline,
            glyphs,
            glyphs_buffer,
        }
    }
}

/// The pass that draws the frame texture into the final frame texture with the analog tv look.
#[derive(Debug)]
pub(crate) struct AnalogPass {
    /// The GPU pipeline of the analog tv look.
    pub(crate) render_pipeline: Option<wgpu::RenderPipeline>,
    /// The uniform data of the pipeline.
    pub(crate) pipeline: AnalogPipeline,
    /// How strong every part of the analog tv look is.
    pub(crate) analog_effect: AnalogEffect,
}

impl AnalogPass {
    /// Creates the pass of the analog tv look.
    #[must_use]
    pub(crate) const fn new(
        render_pipeline: Option<wgpu::RenderPipeline>,
        pipeline: AnalogPipeline,
        analog_effect: AnalogEffect,
    ) -> Self {
        Self {
            render_pipeline,
            pipeline,
            analog_effect,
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

/// The window, the GPU and the layout of the screen.
#[derive(Debug)]
pub(crate) struct RenderConfiguration<'gpu> {
    /// The size of the projection in its own units.
    pub(crate) projection_size: IVec2,
    /// The color the frame texture is cleared with.
    pub(crate) frame_clear_color: FColor,
    /// The window, or `None` when the game draws without one.
    pub(crate) window: Option<Arc<Window>>,
    /// The GPU, or `None` before the graphics are set up.
    pub(crate) gpu_device: Option<GpuOfGame<'gpu>>,
    /// The surface of the window, or `None` without a window.
    pub(crate) surface: Option<SurfaceOfWindow>,
    /// The font page of the text.
    pub(crate) font_page: FontPage,
    /// The matrix from the projection to the screen.
    pub(crate) projection: Mat4,
}

impl<'gpu> RenderConfiguration<'gpu> {
    /// Creates a render configuration.
    ///
    /// # Panics
    ///
    /// Panics when the projection size is not above 0.
    #[must_use]
    pub(crate) fn new(
        projection_size: IVec2,
        frame_clear_color: FColor,
        window: Option<Arc<Window>>,
        gpu_device: Option<GpuOfGame<'gpu>>,
        font_page: FontPage,
        projection: Mat4,
    ) -> Self {
        assert!(
            projection_size.x > 0 && projection_size.y > 0,
            "the projection size {projection_size} of a render configuration is not a size above 0"
        );

        Self {
            projection_size,
            frame_clear_color,
            window,
            gpu_device,
            surface: None,
            font_page,
            projection,
        }
    }
}

/// What a frame draws into: the commands of the frame, the texture of the window and the final
/// frame texture.
#[derive(Debug)]
pub(crate) struct FrameTargets {
    /// The commands of the frame.
    pub(crate) command_buffer: wgpu::CommandEncoder,
    /// The texture of the window the final frame is copied onto, or `None` without a window.
    pub(crate) swapchain_texture: Option<wgpu::SurfaceTexture>,
    /// The view of the final frame texture the last pass of a frame draws into.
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

/// The kinds of the uniform blocks a frame pushes, one GPU buffer each, because the uniform data
/// SDL pushed per pass is written to a GPU buffer before the frame is submitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UniformSlotKind {
    /// The sprites of the world.
    World,
    /// The glyphs of the main menu.
    Ui,
    /// The analog tv look.
    Analog,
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

/// The layout of the texture array and the bind groups the pipelines of asteroid syndicate share.
#[derive(Debug)]
pub(crate) struct BindingsOfRenderer {
    /// The layout of the texture array and its sampler of a fragment shader, at group 1.
    pub(crate) texture_bind_group_layout: wgpu::BindGroupLayout,
    /// The uniform slots.
    pub(crate) uniform_slots: Vec<UniformSlot>,
    /// The bind group of the atlases and the sampler, or `None` before the atlases exist.
    pub(crate) atlas_bind_group: Option<wgpu::BindGroup>,
}

/// What asteroid syndicate draws with.
#[derive(Debug)]
pub(crate) struct Renderer {
    /// The pass of the world.
    pub(crate) world: WorldPass,
    /// The pass of the text.
    pub(crate) ui: UiPass,
    /// The pass of the analog tv look.
    pub(crate) analog: AnalogPass,
    /// The atlases and the font pages as the layers of one texture array.
    pub(crate) atlases: Option<AtlasArray>,
    /// The sampler of the atlases and the frame texture.
    pub(crate) sampler: Option<wgpu::Sampler>,
    /// The unit quad every sprite is drawn on.
    pub(crate) quad_geometry: Option<QuadGeometry>,
    /// The final frame texture: what the last pass of a frame draws, which the window shows and
    /// the tests read back.
    pub(crate) output_texture: Option<wgpu::Texture>,
    /// The size of the frame texture and the final frame texture.
    pub(crate) frame_size: IVec2,
    /// The layouts and the bind groups, or `None` before the pipelines exist.
    pub(crate) bindings: Option<BindingsOfRenderer>,
}

impl Renderer {
    /// Creates a renderer.
    #[must_use]
    #[expect(
        clippy::too_many_arguments,
        reason = "same parameters as the Odin procedure"
    )]
    pub(crate) const fn new(
        world: WorldPass,
        ui: UiPass,
        analog: AnalogPass,
        atlases: Option<AtlasArray>,
        sampler: Option<wgpu::Sampler>,
        quad_geometry: Option<QuadGeometry>,
        output_texture: Option<wgpu::Texture>,
        frame_size: IVec2,
    ) -> Self {
        Self {
            world,
            ui,
            analog,
            atlases,
            sampler,
            quad_geometry,
            output_texture,
            frame_size,
            bindings: None,
        }
    }
}

/// Returns the size of every layer of the atlases, or zero before they exist.
#[must_use]
pub(crate) fn read_layer_size_of_atlases(atlases: Option<&AtlasArray>) -> IVec2 {
    atlases.map_or(IVec2::ZERO, |atlases| atlases.layer_size)
}

/// The glyphs of a font and the height of its lines.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct FontPage {
    /// The height of a line of text.
    pub(crate) line_height: f32,
    /// The glyphs from the first to the last character of the font atlases.
    pub(crate) glyphs: Vec<Glyph>,
}

/// Creates the font page of a font: lays its glyphs out in rows on one page, whose picture it
/// puts in the result surface.
///
/// Returns the page, or `None` when the pack does not hold the font or the font could not be
/// read.
///
/// # Panics
///
/// Panics when the size of the font is not greater than 0.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "the pixels of a font page are far below the size where f32 loses whole pixels"
)]
#[expect(
    clippy::too_many_lines,
    reason = "the font page is laid out in one place, as the Odin procedure does"
)]
pub(crate) fn create_font_page(
    font_path: &str,
    font_size: f32,
    font_page_width: i32,
    font_page_padding: i32,
    font_page_leading: f32,
    asset_pack: &Pack,
    result_surface: &mut Option<image::RgbaImage>,
) -> Option<FontPage> {
    assert!(
        font_size > 0.0,
        "the size of a font is {font_size}, which is not greater than 0"
    );
    let Some(bytes_font) = find_asset_in_pack(asset_pack, font_path) else {
        tracing::error!(
            "asteroid_syndicate | the font {} is not in the pack",
            font_path
        );
        return None;
    };

    let Some(font) = swash::FontRef::from_index(&bytes_font, 0) else {
        tracing::error!(
            "asteroid_syndicate | the font {} could not be opened",
            font_path
        );
        return None;
    };

    let metrics = font.metrics(&[]).scale(font_size);
    let glyph_metrics = font.glyph_metrics(&[]).scale(font_size);
    let charmap = font.charmap();
    let mut scale_context = ScaleContext::new();
    let mut scaler = scale_context
        .builder(font)
        .size(font_size)
        .hint(true)
        .build();
    let mut render = Render::new(&[Source::Outline]);
    let _render_of_the_mask = render.format(Format::Alpha);

    const GLYPH_COUNT: usize = FONT_GLYPH_COUNT as usize;
    let mut glyphs_rendered: Vec<GlyphRendered> = Vec::with_capacity(GLYPH_COUNT);
    for character in (FONT_GLYPH_FIRST..).take(GLYPH_COUNT) {
        let glyph_id = charmap.map(character);
        let advance = glyph_metrics.advance_width(glyph_id).round() as i32;
        let glyph_image = render.render(&mut scaler, glyph_id);
        let (left, top, glyph_surface) = glyph_image.map_or((0, 0, None), |glyph_image| {
            let placement = glyph_image.placement;
            let surface = convert_mask_of_glyph_to_surface(
                &glyph_image.data,
                placement.width,
                placement.height,
            );
            (placement.left, placement.top, surface)
        });

        glyphs_rendered.push(GlyphRendered::new(glyph_surface, left, top, advance));
    }

    let font_height = (metrics.ascent + metrics.descent).ceil();
    let ascent = metrics.ascent.ceil();
    if font_height <= 0.0 {
        tracing::error!(
            "asteroid_syndicate | the font {} has the height {font_height}, which is not above zero",
            font_path
        );
        return None;
    }

    let padding = font_page_padding;
    let mut pen = IVec2::new(padding, padding);
    let mut height_row: i32 = 0;
    let mut height_page: i32 = padding;
    let mut glyphs = Vec::with_capacity(GLYPH_COUNT);
    for glyph_rendered in &glyphs_rendered {
        let mut place_page = FRect::new(0.0, 0.0, 0.0, 0.0);
        if let Some(glyph_surface) = &glyph_rendered.surface {
            let width = i32::try_from(glyph_surface.width()).unwrap_or(i32::MAX);
            let height = i32::try_from(glyph_surface.height()).unwrap_or(i32::MAX);
            if pen.x + width + padding > font_page_width {
                pen.x = padding;
                pen.y += height_row + padding;
                height_row = 0;
            }

            place_page = FRect::new(pen.x as f32, pen.y as f32, width as f32, height as f32);

            pen.x += width + padding;
            height_row = height_row.max(height);
            height_page = pen.y + height_row + padding;
        }

        glyphs.push(Glyph::new(
            place_page,
            Vec2::new(
                glyph_rendered.left as f32,
                ascent - glyph_rendered.top as f32,
            ),
            glyph_rendered.advance as f32,
        ));
    }

    let mut top_glyphs: f32 = 0.0;
    let mut bottom_glyphs: f32 = 0.0;
    for glyph in glyphs.iter().filter(|glyph| glyph.page.h > 0.0) {
        top_glyphs = top_glyphs.min(glyph.offset.y);
        bottom_glyphs = bottom_glyphs.max(glyph.offset.y + glyph.page.h);
    }

    for glyph in &mut glyphs {
        glyph.offset.y -= top_glyphs;
    }

    let line_height = font_height.max(bottom_glyphs - top_glyphs) * font_page_leading;

    let (Ok(page_width), Ok(page_height)) =
        (u32::try_from(font_page_width), u32::try_from(height_page))
    else {
        tracing::error!(
            "asteroid_syndicate | the surface of the font page of {font_page_width} by {height_page} could not be created"
        );
        return None;
    };
    let mut page_surface = image::RgbaImage::new(page_width, page_height);
    for (glyph_rendered, glyph) in glyphs_rendered.iter().zip(&glyphs) {
        let Some(glyph_surface) = &glyph_rendered.surface else {
            continue;
        };

        image::imageops::replace(
            &mut page_surface,
            glyph_surface,
            i64::from(glyph.page.x as i32),
            i64::from(glyph.page.y as i32),
        );
    }

    *result_surface = Some(page_surface);
    let result = FontPage {
        line_height,
        glyphs,
    };

    Some(result)
}

/// A glyph of a font as it is rendered, before it is laid out on the font page.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct GlyphRendered {
    /// The picture of the glyph, or `None` when the glyph has no picture.
    pub(crate) surface: Option<image::RgbaImage>,
    /// How far the picture lies right of the pen.
    pub(crate) left: i32,
    /// How far the picture reaches above the baseline.
    pub(crate) top: i32,
    /// How far the pen moves after the glyph.
    pub(crate) advance: i32,
}

impl GlyphRendered {
    /// Creates a rendered glyph.
    #[must_use]
    pub(crate) const fn new(
        surface: Option<image::RgbaImage>,
        left: i32,
        top: i32,
        advance: i32,
    ) -> Self {
        Self {
            surface,
            left,
            top,
            advance,
        }
    }
}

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

/// The uniform data of the shaders of the sprite pipelines.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct SpritePipeline {
    /// The uniform block of the vertex shader.
    pub(crate) vertex_shader: ShaderSpriteVertex,
}

/// The uniform data of the shaders of the analog pipeline.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct AnalogPipeline {
    /// The uniform block of the fragment shader.
    pub(crate) fragment_shader: ShaderAnalogFragment,
}

/// Returns a white surface of a glyph whose alpha is the coverage of its mask, or `None`
/// when the glyph has no width or height or the mask does not fill the surface.
#[must_use]
fn convert_mask_of_glyph_to_surface(
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<image::RgbaImage> {
    if width == 0 || height == 0 {
        return None;
    }

    let pixels: Vec<u8> = mask
        .iter()
        .flat_map(|coverage| [u8::MAX, u8::MAX, u8::MAX, *coverage])
        .collect();

    image::RgbaImage::from_raw(width, height, pixels)
}

//! The passes the demo draws with, the window and the GPU, the font page of the text, and the
//! wall picture the shadows are cast from.

use std::sync::Arc;

use fenrir_utils::asset_management::{AtlasArray, Pack, find_asset_in_pack};
use fenrir_utils::graphics::{
    FONT_GLYPH_COUNT, FONT_GLYPH_FIRST, FRAME_FORMAT, Gpu, InstanceBuffer, QuadGeometry,
    SpriteInstance, create_color_target_texture, create_properties_with_debug_name,
};
use fenrir_utils::types::{FColor, FRect, IRect};
use glam::{IVec2, Mat4, Vec2};
use swash::scale::{Render, ScaleContext, Source};
use swash::zeno::Format;
use winit::window::Window;

use crate::core_asset_management::create_texture_and_upload_pixels;
use crate::scene_game::{
    CAVE_HEIGHT_IN_PIXELS, CAVE_WIDTH_IN_PIXELS, LIGHT_MAX, SceneGameLook, WALL_MAX,
};
use crate::scene_startup::SceneStartupLook;
use crate::shaders::{
    ShaderLightFragment, ShaderLightVertex, ShaderLightingFragment, ShaderLightingVertex,
    ShaderSpriteFragment, ShaderSpriteVertex,
};

/// The pass that casts the shadows: it walks rays from every light through the wall picture and
/// writes how far each ray reaches into the distance buffer.
#[derive(Debug)]
pub(crate) struct ShadowPass {
    /// The GPU pipeline of the shadow map compute shader.
    pub(crate) pipeline: Option<wgpu::ComputePipeline>,
    /// The distances the rays of every light reach, one row of directions per light.
    pub(crate) distance_buffer: Option<wgpu::Buffer>,
    /// The picture of the walls on the GPU, one texel per pixel of the cave.
    pub(crate) wall_picture_texture: Option<wgpu::Texture>,
    /// The buffer the regions of the wall picture that changed are uploaded through.
    pub(crate) wall_picture_transfer_buffer: Option<wgpu::Buffer>,
    /// The size of the transfer buffer in bytes.
    pub(crate) wall_picture_transfer_capacity: u32,
    /// The format of the wall picture.
    pub(crate) wall_picture_format: wgpu::TextureFormat,
    /// The length of a step of a ray in pixels.
    pub(crate) shadow_step: f32,
    /// How many invocations a workgroup of the shadow map compute shader runs.
    pub(crate) shadow_thread_count: u32,
    /// The picture of the walls, one byte per pixel of the cave.
    pub(crate) wall_pixels: Vec<u8>,
    /// What the wall picture holds and which of its regions to upload.
    pub(crate) wall_picture_update: WallPictureUpdate,
    /// The name of the scene the wall picture was last drawn for.
    pub(crate) scene_kind_name_drawn: &'static str,
}

impl ShadowPass {
    /// Creates the pass of the shadows.
    ///
    /// # Panics
    ///
    /// Panics when the shadow thread count or the shadow step is not greater than 0.
    #[must_use]
    #[expect(
        clippy::too_many_arguments,
        reason = "same parameters as the Odin procedure"
    )]
    #[expect(
        clippy::large_types_passed_by_value,
        reason = "same parameters as the Odin procedure, which takes the wall picture update by value"
    )]
    pub(crate) fn new(
        pipeline: Option<wgpu::ComputePipeline>,
        distance_buffer: Option<wgpu::Buffer>,
        wall_picture_texture: Option<wgpu::Texture>,
        wall_picture_transfer_buffer: Option<wgpu::Buffer>,
        wall_picture_transfer_capacity: u32,
        wall_picture_format: wgpu::TextureFormat,
        shadow_step: f32,
        shadow_thread_count: u32,
        wall_pixels: Vec<u8>,
        wall_picture_update: WallPictureUpdate,
        scene_kind_name_drawn: &'static str,
    ) -> Self {
        assert!(
            shadow_thread_count > 0 && shadow_step > 0.0,
            "the shadow thread count {shadow_thread_count} and shadow step {shadow_step} of a shadow pass are not both greater than 0"
        );

        Self {
            pipeline,
            distance_buffer,
            wall_picture_texture,
            wall_picture_transfer_buffer,
            wall_picture_transfer_capacity,
            wall_picture_format,
            shadow_step,
            shadow_thread_count,
            wall_pixels,
            wall_picture_update,
            scene_kind_name_drawn,
        }
    }
}

/// The pass that clears the frame texture, the floor of the cave.
#[derive(Debug)]
pub(crate) struct WorldPass {
    /// The frame texture.
    pub(crate) target: Option<wgpu::Texture>,
    /// The color the frame texture is cleared with.
    pub(crate) frame_clear_color: FColor,
}

impl WorldPass {
    /// Creates the pass of the world.
    #[must_use]
    pub(crate) const fn new(target: Option<wgpu::Texture>, frame_clear_color: FColor) -> Self {
        Self {
            target,
            frame_clear_color,
        }
    }
}

/// The pass that adds the light of every glow and every torch into the light texture.
#[derive(Debug)]
pub(crate) struct LightPass {
    /// The GPU pipeline of the lights.
    pub(crate) render_pipeline: Option<wgpu::RenderPipeline>,
    /// The uniform data of the pipeline.
    pub(crate) pipeline: LightPipeline,
    /// The light texture.
    pub(crate) target: Option<wgpu::Texture>,
    /// The lights of the frame that shine all around.
    pub(crate) glows: Vec<SpriteInstance>,
    /// The lights of the frame that shine in a beam.
    pub(crate) torches: Vec<SpriteInstance>,
    /// The GPU buffer of the glows.
    pub(crate) glows_buffer: InstanceBuffer,
    /// The GPU buffer of the torches.
    pub(crate) torches_buffer: InstanceBuffer,
    /// The cosine of half the beam of the torches.
    pub(crate) torch_beam_cosine: f32,
    /// The color the light texture is cleared with.
    pub(crate) light_clear_color: FColor,
    /// The format of the light texture.
    pub(crate) light_format: wgpu::TextureFormat,
}

impl LightPass {
    /// Creates the pass of the lights.
    ///
    /// # Panics
    ///
    /// Panics when the torch beam cosine is not between -1 and 1.
    #[must_use]
    #[expect(
        clippy::too_many_arguments,
        reason = "same parameters as the Odin procedure"
    )]
    pub(crate) fn new(
        render_pipeline: Option<wgpu::RenderPipeline>,
        pipeline: LightPipeline,
        target: Option<wgpu::Texture>,
        glows: Vec<SpriteInstance>,
        torches: Vec<SpriteInstance>,
        glows_buffer: InstanceBuffer,
        torches_buffer: InstanceBuffer,
        torch_beam_cosine: f32,
        light_clear_color: FColor,
        light_format: wgpu::TextureFormat,
    ) -> Self {
        assert!(
            (-1.0..=1.0).contains(&torch_beam_cosine),
            "the cosine of a beam is {torch_beam_cosine}, which is not between -1 and 1"
        );

        Self {
            render_pipeline,
            pipeline,
            target,
            glows,
            torches,
            glows_buffer,
            torches_buffer,
            torch_beam_cosine,
            light_clear_color,
            light_format,
        }
    }
}

/// The pass that lights the floor of the frame texture with the light texture into the final
/// frame texture.
#[derive(Debug)]
pub(crate) struct CompositePass {
    /// The GPU pipeline of the lighting.
    pub(crate) render_pipeline: Option<wgpu::RenderPipeline>,
    /// The uniform data of the pipeline.
    pub(crate) pipeline: CompositePipeline,
    /// The frames of the frame texture drawn this frame.
    pub(crate) frames: Vec<SpriteInstance>,
    /// The GPU buffer of the frames.
    pub(crate) frames_buffer: InstanceBuffer,
    /// The ambient light that lights the whole floor, between 0 and 1.
    pub(crate) ambient_light: f32,
}

impl CompositePass {
    /// Creates the pass of the lighting.
    #[must_use]
    pub(crate) const fn new(
        render_pipeline: Option<wgpu::RenderPipeline>,
        pipeline: CompositePipeline,
        frames: Vec<SpriteInstance>,
        frames_buffer: InstanceBuffer,
        ambient_light: f32,
    ) -> Self {
        Self {
            render_pipeline,
            pipeline,
            frames,
            frames_buffer,
            ambient_light,
        }
    }
}

/// The pass that draws the sprites and the glyphs over the lit floor in the final frame texture.
#[derive(Debug)]
pub(crate) struct OverlayPass {
    /// The GPU pipeline of the sprites and the glyphs.
    pub(crate) render_pipeline: Option<wgpu::RenderPipeline>,
    /// The uniform data of the pipeline.
    pub(crate) pipeline: OverlayPipeline,
    /// The sprites of the frame.
    pub(crate) sprites: Vec<SpriteInstance>,
    /// The glyphs of the frame.
    pub(crate) glyphs: Vec<SpriteInstance>,
    /// The GPU buffer of the sprites.
    pub(crate) sprites_buffer: InstanceBuffer,
    /// The GPU buffer of the glyphs.
    pub(crate) glyphs_buffer: InstanceBuffer,
}

impl OverlayPass {
    /// Creates the pass of the overlay.
    #[must_use]
    pub(crate) const fn new(
        render_pipeline: Option<wgpu::RenderPipeline>,
        pipeline: OverlayPipeline,
        sprites: Vec<SpriteInstance>,
        glyphs: Vec<SpriteInstance>,
        sprites_buffer: InstanceBuffer,
        glyphs_buffer: InstanceBuffer,
    ) -> Self {
        Self {
            render_pipeline,
            pipeline,
            sprites,
            glyphs,
            sprites_buffer,
            glyphs_buffer,
        }
    }
}

/// The GPU of the demo: its own, or the one the tests share.
#[derive(Debug)]
pub(crate) enum GpuOfGame<'gpu> {
    /// The GPU the demo started for its window.
    Owned(Box<Gpu>),
    /// The GPU the tests share, which the demo borrows.
    Shared(&'gpu Gpu),
}

/// Returns the GPU of the demo.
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

/// The window, the GPU and the look of the scenes.
#[derive(Debug)]
pub(crate) struct RenderConfiguration<'gpu> {
    /// The size of the projection in its own units.
    pub(crate) projection_size: IVec2,
    /// The color the final frame texture is cleared with.
    pub(crate) output_clear_color: FColor,
    /// How many directions the shadow map of a light holds.
    pub(crate) shadow_direction_count: u32,
    /// The look of the startup scene.
    pub(crate) scene_startup_look: SceneStartupLook,
    /// The look of the game scene.
    pub(crate) scene_game_look: SceneGameLook,
    /// The window, or `None` when the demo draws without one.
    pub(crate) window: Option<Arc<Window>>,
    /// The GPU, or `None` before the graphics are set up.
    pub(crate) gpu_device: Option<GpuOfGame<'gpu>>,
    /// The surface of the window, or `None` without a window.
    pub(crate) surface: Option<SurfaceOfWindow>,
    /// The font page of the text.
    pub(crate) font_page: FontPage,
    /// Where the start item of the startup scene lies on the projection.
    pub(crate) frect_start_item: FRect,
    /// The matrix from the projection to the screen.
    pub(crate) projection: Mat4,
}

impl<'gpu> RenderConfiguration<'gpu> {
    /// Creates a render configuration.
    ///
    /// # Panics
    ///
    /// Panics when the projection size is not above 0 or the shadow direction count is 0.
    #[must_use]
    #[expect(
        clippy::too_many_arguments,
        reason = "same parameters as the Odin procedure"
    )]
    pub(crate) fn new(
        projection_size: IVec2,
        output_clear_color: FColor,
        shadow_direction_count: u32,
        scene_startup_look: SceneStartupLook,
        scene_game_look: SceneGameLook,
        window: Option<Arc<Window>>,
        gpu_device: Option<GpuOfGame<'gpu>>,
        font_page: FontPage,
        frect_start_item: FRect,
        projection: Mat4,
    ) -> Self {
        assert!(
            projection_size.x > 0 && projection_size.y > 0,
            "the projection size {projection_size} of a render configuration is not a size above 0"
        );

        assert!(
            shadow_direction_count > 0,
            "the shadow direction count {shadow_direction_count} of a render configuration is not greater than 0"
        );

        Self {
            projection_size,
            output_clear_color,
            shadow_direction_count,
            scene_startup_look,
            scene_game_look,
            window,
            gpu_device,
            surface: None,
            font_page,
            frect_start_item,
            projection,
        }
    }
}

/// The kinds of the uniform blocks a frame writes, one GPU buffer each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UniformSlotKind {
    /// The light vertex shader of the glows.
    LightGlowsVertex,
    /// The light fragment shader of the glows.
    LightGlowsFragment,
    /// The light vertex shader of the torches.
    LightTorchesVertex,
    /// The light fragment shader of the torches.
    LightTorchesFragment,
    /// The lighting fragment shader of the composite pass.
    CompositeFragment,
    /// The sprite vertex shader of the overlay pass.
    OverlayVertex,
    /// The shadow map compute shader of the glows.
    ShadowGlows,
    /// The shadow map compute shader of the torches.
    ShadowTorches,
}

/// The GPU buffer of a uniform block and its bind group.
#[derive(Debug)]
pub(crate) struct UniformSlot {
    /// The kind of the slot.
    pub(crate) kind: UniformSlotKind,
    /// The GPU buffer of the uniform block.
    pub(crate) buffer: wgpu::Buffer,
    /// The bind group of the buffer.
    pub(crate) bind_group: wgpu::BindGroup,
}

/// The layouts and the bind groups the pipelines of the demo share.
#[derive(Debug)]
pub(crate) struct BindingsOfRenderer {
    /// The layout of the frame texture and the light texture and their samplers of a fragment
    /// shader, at group 1.
    pub(crate) frame_and_light_bind_group_layout: wgpu::BindGroupLayout,
    /// The layout of the distance buffer a fragment shader reads, at group 1.
    pub(crate) distance_bind_group_layout: wgpu::BindGroupLayout,
    /// The layout of the wall picture, its sampler and the lights the compute shader reads, at
    /// group 0.
    pub(crate) shadow_bind_group_layout: wgpu::BindGroupLayout,
    /// The layout of the distance buffer the compute shader writes, at group 1.
    pub(crate) shadow_distance_bind_group_layout: wgpu::BindGroupLayout,
    /// The uniform slots.
    pub(crate) uniform_slots: Vec<UniformSlot>,
    /// The bind group of the atlases and the sampler, or `None` before the atlases exist.
    pub(crate) atlas_bind_group: Option<wgpu::BindGroup>,
}

/// What the demo draws with.
#[derive(Debug)]
pub(crate) struct Renderer {
    /// The pass of the shadows.
    pub(crate) shadow: ShadowPass,
    /// The pass of the floor.
    pub(crate) world: WorldPass,
    /// The pass of the lights.
    pub(crate) light: LightPass,
    /// The pass of the lighting.
    pub(crate) composite: CompositePass,
    /// The pass of the sprites and the glyphs.
    pub(crate) overlay: OverlayPass,
    /// The atlases and the font page as the layers of one texture array.
    pub(crate) atlases: Option<AtlasArray>,
    /// The sampler of the atlases, the frame textures and the wall picture.
    pub(crate) sampler: Option<wgpu::Sampler>,
    /// The unit quad every sprite is drawn on.
    pub(crate) quad_geometry: Option<QuadGeometry>,
    /// The final frame texture: what the composite and the overlay pass draw, which the window
    /// shows and the tests read back.
    pub(crate) output_texture: Option<wgpu::Texture>,
    /// The size of the frame textures.
    pub(crate) frame_size: IVec2,
    /// The places of the last tick, to draw between ticks.
    pub(crate) previous_tick: PreviousTick,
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
        shadow: ShadowPass,
        world: WorldPass,
        light: LightPass,
        composite: CompositePass,
        overlay: OverlayPass,
        atlases: Option<AtlasArray>,
        sampler: Option<wgpu::Sampler>,
        quad_geometry: Option<QuadGeometry>,
        output_texture: Option<wgpu::Texture>,
        frame_size: IVec2,
        previous_tick: PreviousTick,
    ) -> Self {
        Self {
            shadow,
            world,
            light,
            composite,
            overlay,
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

/// What a frame draws into: the commands of the frame, the texture of the window and the final
/// frame texture.
#[derive(Debug)]
pub(crate) struct GpuFrame {
    /// The commands of the frame.
    pub(crate) command_buffer: wgpu::CommandEncoder,
    /// The texture of the window the final frame is copied onto, or `None` without a window.
    pub(crate) swapchain_texture: Option<wgpu::SurfaceTexture>,
    /// The view of the final frame texture the composite and the overlay pass draw into.
    pub(crate) output_texture: wgpu::TextureView,
}

impl GpuFrame {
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

/// The glyphs of a font and the height of its lines.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct FontPage {
    /// The height of a line of text.
    pub(crate) line_height: f32,
    /// The glyphs from the first to the last character of the font atlases.
    pub(crate) glyphs: Vec<Glyph>,
}

/// Creates the font page of the font at a path of the pack, drawn at a size in pixels per em:
/// lays its glyphs out in rows on one page, whose picture it puts in the result surface.
///
/// Returns the page, or `None` when the pack does not hold the font or the font could not be
/// read.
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
    let Some(bytes_of_the_font) = find_asset_in_pack(asset_pack, font_path) else {
        tracing::error!(
            "many_lights_demo | the font {} is not in the pack",
            font_path
        );
        return None;
    };

    let Some(font) = swash::FontRef::from_index(&bytes_of_the_font, 0) else {
        tracing::error!(
            "many_lights_demo | the font {} could not be opened",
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
            "many_lights_demo | the font {} has the height {font_height}, which is not above zero",
            font_path
        );
        return None;
    }

    let padding = font_page_padding;
    let mut pen = IVec2::new(padding, padding);
    let mut row_height: i32 = 0;
    let mut page_height: i32 = padding;
    let mut glyphs = Vec::with_capacity(GLYPH_COUNT);
    for glyph_rendered in &mut glyphs_rendered {
        let mut place_on_the_page = FRect::new(0.0, 0.0, 0.0, 0.0);
        if let Some(glyph_surface) = &glyph_rendered.surface {
            let width = i32::try_from(glyph_surface.width()).unwrap_or(i32::MAX);
            let height = i32::try_from(glyph_surface.height()).unwrap_or(i32::MAX);
            if pen.x + width + padding > font_page_width {
                pen.x = padding;
                pen.y += row_height + padding;
                row_height = 0;
            }

            place_on_the_page = FRect::new(pen.x as f32, pen.y as f32, width as f32, height as f32);

            pen.x += width + padding;
            row_height = row_height.max(height);
            page_height = pen.y + row_height + padding;
        }

        glyph_rendered.page = place_on_the_page;
        glyphs.push(Glyph::new(
            place_on_the_page,
            Vec2::new(
                glyph_rendered.left as f32,
                ascent - glyph_rendered.top as f32,
            ),
            glyph_rendered.advance as f32,
        ));
    }

    let mut highest: f32 = 0.0;
    let mut lowest: f32 = 0.0;
    for glyph in glyphs.iter().filter(|glyph| glyph.page.h > 0.0) {
        highest = highest.min(glyph.offset.y);
        lowest = lowest.max(glyph.offset.y + glyph.page.h);
    }

    for glyph in &mut glyphs {
        glyph.offset.y -= highest;
    }

    let line_height = font_height.max(lowest - highest) * font_page_leading;

    let (Ok(page_width), Ok(page_height)) =
        (u32::try_from(font_page_width), u32::try_from(page_height))
    else {
        tracing::error!(
            "many_lights_demo | the surface of the font page of {font_page_width} by {page_height} could not be created"
        );
        return None;
    };
    let mut page_surface = image::RgbaImage::new(page_width, page_height);
    for glyph_rendered in &glyphs_rendered {
        let Some(glyph_surface) = &glyph_rendered.surface else {
            continue;
        };

        image::imageops::replace(
            &mut page_surface,
            glyph_surface,
            i64::from(glyph_rendered.page.x as i32),
            i64::from(glyph_rendered.page.y as i32),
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
    /// Where the glyph lies on the font page, once it is laid out.
    pub(crate) page: FRect,
}

impl GlyphRendered {
    /// Creates a rendered glyph that is not laid out on the font page yet.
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
            page: FRect {
                x: 0.0,
                y: 0.0,
                w: 0.0,
                h: 0.0,
            },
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

/// The uniform data of the shaders of the light pipeline.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct LightPipeline {
    /// The uniform block of the vertex shader.
    pub(crate) vertex_shader: ShaderLightVertex,
    /// The uniform block of the fragment shader.
    pub(crate) fragment_shader: ShaderLightFragment,
}

/// The uniform data of the shaders of the composite pipeline.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct CompositePipeline {
    /// The uniform block of the vertex shader.
    pub(crate) vertex_shader: ShaderLightingVertex,
    /// The uniform block of the fragment shader.
    pub(crate) fragment_shader: ShaderLightingFragment,
}

/// The uniform data of the shaders of the overlay pipeline.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct OverlayPipeline {
    /// The uniform block of the vertex shader.
    pub(crate) vertex_shader: ShaderSpriteVertex,
    /// The uniform block of the fragment shader.
    pub(crate) fragment_shader: ShaderSpriteFragment,
}

/// What the wall picture holds and which of its regions changed since the last frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WallPictureUpdate {
    /// The walls the wall picture holds.
    pub(crate) walls_in_the_picture: [IRect; WALL_MAX],
    /// How many walls the wall picture holds.
    pub(crate) wall_count_in_the_picture: usize,
    /// The regions of the wall picture to upload.
    pub(crate) regions_to_upload: [IRect; WALL_MAX],
    /// How many regions to upload.
    pub(crate) region_count: usize,
}

impl Default for WallPictureUpdate {
    fn default() -> Self {
        Self {
            walls_in_the_picture: [IRect::default(); WALL_MAX],
            wall_count_in_the_picture: 0,
            regions_to_upload: [IRect::default(); WALL_MAX],
            region_count: 0,
        }
    }
}

/// The places of the last tick, to draw between ticks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PreviousTick {
    /// The name of the scene of the tick.
    pub(crate) scene_kind_name: &'static str,
    /// Where every light was and the velocity it had, one entry per light.
    pub(crate) lights: Vec<LightOfPreviousTick>,
    /// How many lights there were.
    pub(crate) light_count: usize,
    /// Where every wall was.
    pub(crate) wall_places: [IVec2; WALL_MAX],
    /// How many walls there were.
    pub(crate) wall_count: usize,
}

impl Default for PreviousTick {
    fn default() -> Self {
        Self {
            scene_kind_name: "",
            lights: vec![LightOfPreviousTick::default(); LIGHT_MAX],
            light_count: 0,
            wall_places: [IVec2::ZERO; WALL_MAX],
            wall_count: 0,
        }
    }
}

/// A light as the last tick left it, to draw between ticks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct LightOfPreviousTick {
    /// Where the light was.
    pub(crate) place: IVec2,
    /// The velocity the light had.
    pub(crate) velocity: IVec2,
}

impl LightOfPreviousTick {
    /// Creates a light of the last tick at a place with a velocity.
    #[must_use]
    pub(crate) const fn new(place: IVec2, velocity: IVec2) -> Self {
        Self { place, velocity }
    }
}

/// Returns whether the frame texture, the light texture and the final frame texture are there.
#[must_use]
pub(crate) const fn are_frame_textures_present(
    world_target: Option<&wgpu::Texture>,
    light_target: Option<&wgpu::Texture>,
    output_texture: Option<&wgpu::Texture>,
) -> bool {
    world_target.is_some() && light_target.is_some() && output_texture.is_some()
}

/// Makes the frame texture, the light texture and the final frame texture a size.
///
/// Returns whether the textures have the size.
#[must_use]
pub(crate) fn fit_frame_textures_to_size(
    world_target: &mut Option<wgpu::Texture>,
    light_target: &mut Option<wgpu::Texture>,
    output_texture: &mut Option<wgpu::Texture>,
    frame_size: &mut IVec2,
    gpu_device: &Gpu,
    light_format: wgpu::TextureFormat,
    size: IVec2,
) -> bool {
    if size.x <= 0 || size.y <= 0 {
        tracing::error!(
            "many_lights_demo | the render targets cannot be built at {} by {}",
            size.x,
            size.y
        );
        return false;
    }

    if are_frame_textures_present(
        world_target.as_ref(),
        light_target.as_ref(),
        output_texture.as_ref(),
    ) && *frame_size == size
    {
        return true;
    }

    *world_target = create_color_target_texture(
        gpu_device,
        FRAME_FORMAT,
        size,
        "many_lights_demo frame texture",
    );
    *light_target = create_color_target_texture(
        gpu_device,
        light_format,
        size,
        "many_lights_demo light texture",
    );
    *output_texture = create_color_target_texture(
        gpu_device,
        FRAME_FORMAT,
        size,
        "many_lights_demo output texture",
    );

    if !are_frame_textures_present(
        world_target.as_ref(),
        light_target.as_ref(),
        output_texture.as_ref(),
    ) {
        *world_target = None;
        *light_target = None;
        *output_texture = None;
        *frame_size = IVec2::ZERO;
        return false;
    }

    *frame_size = size;
    tracing::debug!(
        "many_lights_demo | the render targets are rebuilt at {} by {}",
        size.x,
        size.y
    );

    true
}

/// Uploads the regions of the wall picture that changed through the transfer buffer, which grows
/// when the regions do not fit. The rows of every region start at the row alignment of a copy
/// into a texture.
#[expect(
    clippy::cast_sign_loss,
    reason = "the regions lie inside the wall picture, so their places and sizes are not negative"
)]
pub(crate) fn upload_regions_of_wall_picture(
    command_buffer: &mut wgpu::CommandEncoder,
    shadow: &mut ShadowPass,
    gpu_device: &Gpu,
    wall_pixels: &[u8],
    regions: &[IRect],
) {
    let Some(wall_picture_texture) = &shadow.wall_picture_texture else {
        return;
    };

    let mut size: u64 = 0;
    for region in regions {
        size += u64::from(calculate_row_size_of_region_upload(region.w)) * region.h.max(0) as u64;
    }

    if size == 0 {
        return;
    }

    let Ok(size) = u32::try_from(size) else {
        return;
    };

    if shadow.wall_picture_transfer_buffer.is_none() || size > shadow.wall_picture_transfer_capacity
    {
        let label =
            create_properties_with_debug_name("many_lights_demo wall picture transfer buffer");
        let transfer_buffer_grown = gpu_device.device.create_buffer(&wgpu::BufferDescriptor {
            label: label.as_deref(),
            size: u64::from(size),
            usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        shadow.wall_picture_transfer_buffer = Some(transfer_buffer_grown);
        shadow.wall_picture_transfer_capacity = size;
    }

    let Some(transfer_buffer) = &shadow.wall_picture_transfer_buffer else {
        return;
    };

    let Ok(size_of_the_bytes) = usize::try_from(size) else {
        return;
    };
    let mut transfer_bytes = vec![0_u8; size_of_the_bytes];
    let mut offset = 0;
    for region in regions {
        let width = region.w.max(0) as usize;
        let row_size = calculate_row_size_of_region_upload(region.w) as usize;
        for row in region.y..region.y + region.h {
            let first = row as usize * CAVE_WIDTH_IN_PIXELS as usize + region.x as usize;
            if let (Some(destination), Some(source)) = (
                transfer_bytes.get_mut(offset..offset + width),
                wall_pixels.get(first..first + width),
            ) {
                destination.copy_from_slice(source);
            }
            offset += row_size;
        }
    }

    gpu_device
        .queue
        .write_buffer(transfer_buffer, 0, &transfer_bytes);

    let mut offset: u64 = 0;
    for region in regions {
        let region_size =
            u64::from(calculate_row_size_of_region_upload(region.w)) * region.h.max(0) as u64;
        if region.w <= 0 || region.h <= 0 {
            continue;
        }

        command_buffer.copy_buffer_to_texture(
            wgpu::TexelCopyBufferInfo {
                buffer: transfer_buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset,
                    bytes_per_row: Some(calculate_row_size_of_region_upload(region.w)),
                    rows_per_image: Some(region.h as u32),
                },
            },
            wgpu::TexelCopyTextureInfo {
                texture: wall_picture_texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: region.x as u32,
                    y: region.y as u32,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width: region.w as u32,
                height: region.h as u32,
                depth_or_array_layers: 1,
            },
        );
        offset += region_size;
    }
}

/// Uploads the whole wall picture into a new texture.
///
/// Returns the new texture, or `None` when it could not be created.
#[must_use]
#[expect(
    clippy::cast_sign_loss,
    reason = "the cave has a positive size in pixels"
)]
pub(crate) fn upload_wall_picture_anew(
    gpu_device: &Gpu,
    wall_picture_format: wgpu::TextureFormat,
    wall_pixels: &[u8],
) -> Option<wgpu::Texture> {
    let size = IVec2::new(CAVE_WIDTH_IN_PIXELS, CAVE_HEIGHT_IN_PIXELS);
    create_texture_and_upload_pixels(
        gpu_device,
        wall_pixels,
        size.x as u32,
        size.y as u32,
        size.x as u32,
        wall_picture_format,
        "many_lights_demo wall picture",
    )
}

/// Returns the size in bytes of a row of a region of the wall picture in the upload buffer:
/// its width at one byte per pixel, rounded up to the row alignment of a wgpu copy. A negative
/// width counts as 0.
#[must_use]
#[expect(
    clippy::cast_sign_loss,
    reason = "a region of the wall picture has no negative width"
)]
const fn calculate_row_size_of_region_upload(width: i32) -> u32 {
    let width = if width < 0 { 0 } else { width as u32 };

    width.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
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

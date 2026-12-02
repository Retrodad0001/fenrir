//! Sets up the graphics of dimpact chill game, builds the font pages, and draws the sprites, the
//! text and the frames of the passes.

use std::iter;
use std::sync::Arc;
use std::time::Duration;

use fenrir_utils::asset_management::{
    AtlasArray, Pack, SHADER_BINARY_EXTENSION, create_atlas_array, find_asset_in_pack,
    load_code_shader,
};
use fenrir_utils::graphics::{
    ATLAS_FORMAT, BLIT_FILTER, FONT_GLYPH_COUNT, FONT_GLYPH_FIRST, FONT_GLYPH_LAST, GPU_BACKENDS,
    Gpu, NO_TINT_COLOR, QUAD_INDEX_COUNT, QUAD_VERTEX_BUFFER_SLOT, QuadGeometry,
    SAMPLER_ADDRESS_MODE, SAMPLER_FILTER, SAMPLER_MIPMAP_MODE, SPRITE_INSTANCE_BUFFER_SLOT,
    SpriteInstance, SpriteVertexInputs, WINDOW_IS_RESIZABLE, bind_quad_and_instances,
    create_color_target_texture, create_quad_geometry, create_sprite_instance_from_page,
    create_sprite_vertex_layout,
};
use fenrir_utils::math::get_camera_matrix_2d;
use fenrir_utils::types::{Camera2D, FColor, FRect};
use glam::{IVec2, Mat2, Mat4, Vec2, Vec3};
use swash::scale::{Render, ScaleContext, Source};
use swash::zeno::Format;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::error::OsError;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::platform::pump_events::{EventLoopExtPumpEvents, PumpStatus};
use winit::window::{Window, WindowAttributes, WindowId};

use crate::DebugInfo;
use crate::atlas_generated::AtlasSpriteKind;
use crate::atlas_sprites_generated::{ATLAS_FILE, frame_of_sprite};
use crate::core_asset_management::{
    PixelFormat, determine_pixel_format_based_on_texture_format, load_surface_of_image_from_pack,
};
use crate::core_debug::DebugDrawData;
use crate::core_entities::ENEMY_KIND_COUNT;
use crate::core_graphics::{
    BindingsOfRenderer, Font, FontDescription, FontId, FontPage, FrameTargets, Glyph, GpuOfGame,
    Logo, LogoId, NPatchInfo, OverlayPass, PostPass, PostPipeline, QuitChoice, RenderConfiguration,
    Renderer, SurfaceOfWindow, UiPass, UniformSlot, UniformSlotKind, WorldPass,
    create_render_configuration_of_dimpact_chill_game, read_gpu_of_game,
};
use crate::core_input::WindowEvents;
use crate::scene_startup::{MenuChoice, SceneStartupLook};
use crate::world_constants::TILE_SIZE;
use crate::{
    GAME_TITLE, MENU_CHOICE_KIND_COUNT, MENU_CHOICE_KINDS, QUIT_CHOICE_KIND_COUNT,
    QUIT_CHOICE_KINDS, calculate_index_of_menu_choice, calculate_index_of_quit_choice,
    read_of_menu_choice_kind, read_of_quit_choice_kind,
};

/// The logo of dimpact.
pub(crate) const DIMPACT_LOGO_ID: LogoId = LogoId(0);
/// The sprite frame of each enemy kind.
pub(crate) const ENEMY_ATLAS_SPRITES: [AtlasSpriteKind; ENEMY_KIND_COUNT] = [
    AtlasSpriteKind::Slime0,
    AtlasSpriteKind::Skeleton0,
    AtlasSpriteKind::Necromancer0,
    AtlasSpriteKind::Bat0,
];
/// The tint of the enemies.
pub(crate) const ENEMY_COLOR: FColor = FColor {
    r: 0.902,
    g: 0.118,
    b: 0.118,
    a: 1.0,
};
/// How many fonts there are.
pub(crate) const FONT_COUNT: usize = HUD_FONT_ID.0 + 1;
/// The font of the HUD, drawn at the resolution of the frame.
pub(crate) const HUD_FONT_ID: FontId = FontId(1);
/// How many logos there are.
pub(crate) const LOGO_MAX: usize = 1;
/// How many pixels of the projection one meter of the world takes.
pub(crate) const PIXELS_PER_METER: i32 = 100;
/// The sprite frame of the player.
pub(crate) const PLAYER_ATLAS_SPRITE: AtlasSpriteKind = AtlasSpriteKind::Player1_0;
/// The tint of the player.
pub(crate) const PLAYER_COLOR: FColor = FColor {
    r: 0.157,
    g: 0.392,
    b: 1.0,
    a: 1.0,
};
/// The font of the text.
pub(crate) const TEXT_FONT_ID: FontId = FontId(0);

/// The size of the window when it opens.
pub(crate) const WINDOW_SIZE: IVec2 = IVec2::new(1536, 864);

/// Where the game draws: into a window it opens, or without a window on the GPU the tests share.
#[derive(Debug)]
pub(crate) enum GraphicsKind<'a, 'gpu> {
    /// A window the event loop opens, with a GPU of its own.
    Window {
        /// The event loop of the window.
        event_loop: &'a mut EventLoop<()>,
        /// The events of the window, which also open it.
        window_events: &'a mut WindowEvents,
    },
    /// No window, on a GPU the game borrows, drawing at a size in pixels.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "only the tests draw without a window, on the GPU they share"
        )
    )]
    Headless {
        /// The GPU the game borrows.
        gpu: &'gpu Gpu,
        /// The size in pixels the game draws at, as the size of a window.
        window_size: IVec2,
    },
}

/// What a render pass does with its target before it draws, as `sdl.GPULoadOp`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LoadOpKind {
    /// The target keeps what is drawn.
    Load,
    /// The target is cleared to the background color.
    Clear,
}

/// Returns whether the frame texture and the final frame texture are there.
#[must_use]
pub(crate) const fn are_frame_textures_present(
    world_target: Option<&wgpu::Texture>,
    output_texture: Option<&wgpu::Texture>,
) -> bool {
    world_target.is_some() && output_texture.is_some()
}

/// Starts the commands of a frame: acquires the texture of the window, or without a window takes
/// the size it draws at, and fits the frame textures to that size. Every pass draws into the
/// final frame texture, which the end of the frame copies onto the window.
///
/// Returns `None` when the window has no pixels, its texture cannot be acquired, or the frame
/// textures cannot be fit to it.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the surface and the size without a window wgpu needs"
)]
pub(crate) fn begin_frame(
    world_target: &mut Option<wgpu::Texture>,
    output_texture: &mut Option<wgpu::Texture>,
    frame_size: &mut IVec2,
    gpu_device: &Gpu,
    window: Option<&Window>,
    surface: Option<&mut SurfaceOfWindow>,
    window_size_without_window: IVec2,
    frame_format: wgpu::TextureFormat,
) -> Option<FrameTargets> {
    let (swapchain_texture, swapchain_size) = match (window, surface) {
        (Some(window), Some(surface_of_the_window)) => {
            let size_of_the_window = read_pixel_size_of_window(Some(window), IVec2::ZERO);
            configure_surface_of_window(gpu_device, surface_of_the_window, size_of_the_window);
            let swapchain_texture = acquire_texture_of_surface(gpu_device, surface_of_the_window)?;
            let size = swapchain_texture.texture.size();
            let swapchain_size = IVec2::new(
                i32::try_from(size.width).unwrap_or(0),
                i32::try_from(size.height).unwrap_or(0),
            );
            (Some(swapchain_texture), swapchain_size)
        }
        (Some(_) | None, None) | (None, Some(_)) => (None, window_size_without_window),
    };

    if swapchain_size.x <= 0
        || swapchain_size.y <= 0
        || !try_fit_frame_textures_to_size(
            world_target,
            output_texture,
            frame_size,
            gpu_device,
            frame_format,
            swapchain_size,
        )
    {
        return None;
    }

    let texture_of_the_output = output_texture
        .as_ref()?
        .create_view(&wgpu::TextureViewDescriptor::default());
    let command_buffer =
        gpu_device
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dimpact_chill_game frame"),
            });

    Some(FrameTargets::new(
        command_buffer,
        swapchain_texture,
        texture_of_the_output,
    ))
}

/// Starts a render pass into a target, after the uniform block of the vertex shader of its
/// pipeline is pushed to its slot.
#[must_use]
pub(crate) fn begin_render_pass_with_view<'a>(
    command_buffer: &'a mut wgpu::CommandEncoder,
    target: &wgpu::TextureView,
    load_op: LoadOpKind,
    background_color: FColor,
    bytes_of_the_vertex_shader: &[u8],
    uniform_slot: Option<&UniformSlot>,
    gpu_device: &Gpu,
) -> wgpu::RenderPass<'a> {
    let load = match load_op {
        LoadOpKind::Load => wgpu::LoadOp::Load,
        LoadOpKind::Clear => wgpu::LoadOp::Clear(convert_fcolor_to_wgpu_color(background_color)),
    };
    let result = command_buffer.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("dimpact_chill_game pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });

    push_shaders_of_pipeline(&gpu_device.queue, uniform_slot, bytes_of_the_vertex_shader);

    result
}

/// A glyph of a font while its font page is built: its picture, its metrics and its place on the
/// page.
#[derive(Debug)]
struct GlyphOfFontPage {
    /// The picture of the glyph, or `None` when the glyph draws nothing.
    surface: Option<image::RgbaImage>,
    /// The size of the picture in texels.
    size: IVec2,
    /// How far the picture starts right of the pen.
    left: i32,
    /// How far the picture starts above the baseline.
    top: i32,
    /// How far the pen moves after the glyph.
    advance: i32,
    /// The place of the picture on the font page.
    place: FRect,
}

/// Builds the font page of a font at a number of texels per unit of the projection: lays its
/// glyphs out in rows on one page and draws them onto its picture.
///
/// Returns `None` when the pack does not hold the font, it could not be read, or it has no
/// height.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "the texels of a font page are far below the size where f32 loses whole texels"
)]
#[expect(
    clippy::too_many_lines,
    reason = "the font page is built in one procedure, as in the Odin code"
)]
pub(crate) fn build_font_page(
    font_description: FontDescription,
    texels_per_unit: f32,
    pixel_format: PixelFormat,
    font_page_width: i32,
    font_page_padding: i32,
    font_page_leading: f32,
    asset_pack: &Pack,
) -> Option<FontPage> {
    let file = font_description.path;
    let Some(bytes_of_the_font) = find_asset_in_pack(asset_pack, file) else {
        tracing::warn!("dimpact_chill_game | the font {file} is not in the pack");
        return None;
    };

    let Some(font) = swash::FontRef::from_index(&bytes_of_the_font, 0) else {
        tracing::warn!("dimpact_chill_game | the font {file} could not be opened");
        return None;
    };

    let size_in_texels = font_description.size * texels_per_unit;
    let metrics = font.metrics(&[]).scale(size_in_texels);
    let glyph_metrics = font.glyph_metrics(&[]).scale(size_in_texels);
    let charmap = font.charmap();
    let mut scale_context = ScaleContext::new();
    let mut scaler = scale_context
        .builder(font)
        .size(size_in_texels)
        .hint(true)
        .build();
    let mut render = Render::new(&[Source::Outline]);
    let _render_of_the_mask = render.format(Format::Alpha);

    let glyph_count = FONT_GLYPH_COUNT as usize;
    let mut glyphs_of_the_page: Vec<GlyphOfFontPage> = Vec::with_capacity(glyph_count);
    for character in (FONT_GLYPH_FIRST..).take(glyph_count) {
        let glyph_id = charmap.map(character);
        let advance = glyph_metrics.advance_width(glyph_id).round() as i32;
        let glyph_image = render.render(&mut scaler, glyph_id);
        let (left, top, glyph_surface) = glyph_image.map_or((0, 0, None), |glyph_image| {
            let placement = glyph_image.placement;
            let surface = convert_mask_of_glyph_to_surface(
                &glyph_image.data,
                placement.width,
                placement.height,
                pixel_format,
            );
            (placement.left, placement.top, surface)
        });

        let size = glyph_surface.as_ref().map_or(IVec2::ZERO, |surface| {
            IVec2::new(
                i32::try_from(surface.width()).unwrap_or(0),
                i32::try_from(surface.height()).unwrap_or(0),
            )
        });
        glyphs_of_the_page.push(GlyphOfFontPage {
            surface: glyph_surface,
            size,
            left,
            top,
            advance,
            place: FRect::default(),
        });
    }

    let ascent = metrics.ascent.ceil();
    let font_height = (metrics.ascent + metrics.descent).ceil();
    if font_height <= 0.0 {
        tracing::warn!("dimpact_chill_game | font_height {font_height} is not above zero");
        return None;
    }

    let mut pen = IVec2::new(font_page_padding, font_page_padding);
    let mut row_height: i32 = 0;
    let mut page_height: i32 = font_page_padding;
    for glyph_of_the_page in &mut glyphs_of_the_page {
        let glyph_size = glyph_of_the_page.size;
        if glyph_size.x <= 0 || glyph_size.y <= 0 {
            continue;
        }

        if pen.x + glyph_size.x + font_page_padding > font_page_width {
            pen.x = font_page_padding;
            pen.y += row_height + font_page_padding;
            row_height = 0;
        }

        glyph_of_the_page.place = FRect::new(
            pen.x as f32,
            pen.y as f32,
            glyph_size.x as f32,
            glyph_size.y as f32,
        );

        pen.x += glyph_size.x + font_page_padding;
        row_height = row_height.max(glyph_size.y);
        page_height = pen.y + row_height + font_page_padding;
    }

    let mut glyphs: Vec<Glyph> = glyphs_of_the_page
        .iter()
        .map(|glyph_of_the_page| {
            Glyph::new(
                glyph_of_the_page.place,
                Vec2::new(
                    glyph_of_the_page.left as f32,
                    ascent - glyph_of_the_page.top as f32,
                ),
                glyph_of_the_page.advance as f32,
            )
        })
        .collect();

    let mut top_of_the_glyphs: f32 = 0.0;
    let mut bottom_of_the_glyphs: f32 = 0.0;
    for glyph in glyphs.iter().filter(|glyph| glyph.page.h > 0.0) {
        top_of_the_glyphs = top_of_the_glyphs.min(glyph.offset.y);
        bottom_of_the_glyphs = bottom_of_the_glyphs.max(glyph.offset.y + glyph.page.h);
    }

    for glyph in &mut glyphs {
        glyph.offset.y -= top_of_the_glyphs;
    }

    let line_height = font_height.max(bottom_of_the_glyphs - top_of_the_glyphs) * font_page_leading;

    let (Ok(page_width), Ok(page_height)) =
        (u32::try_from(font_page_width), u32::try_from(page_height))
    else {
        tracing::warn!(
            "dimpact_chill_game | the surface of the font page could not be created: {font_page_width} by {page_height}"
        );
        return None;
    };
    let mut page_surface = image::RgbaImage::new(page_width, page_height);
    for glyph_of_the_page in &glyphs_of_the_page {
        let Some(glyph_surface) = &glyph_of_the_page.surface else {
            continue;
        };

        image::imageops::replace(
            &mut page_surface,
            glyph_surface,
            i64::from(glyph_of_the_page.place.x as i32),
            i64::from(glyph_of_the_page.place.y as i32),
        );
    }

    Some(FontPage::new(
        Some(page_surface),
        line_height,
        texels_per_unit,
        glyphs,
    ))
}

/// Builds the font pages again whose scale no longer fits the frame: the fonts drawn at the
/// resolution of the frame take as many texels per unit as the frame has pixels per unit of the
/// projection, the others one.
///
/// Returns whether a font page was built.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
#[expect(
    clippy::cast_precision_loss,
    reason = "the frame and the projection are far below the size where f32 loses whole pixels"
)]
#[expect(
    clippy::useless_let_if_seq,
    reason = "the values are set as the Odin procedure sets them"
)]
pub(crate) fn build_font_pages_at_scale_of_window(
    frame_size: IVec2,
    projection_size: IVec2,
    font_page_format: wgpu::TextureFormat,
    font_page_width: i32,
    font_page_padding: i32,
    font_page_leading: f32,
    fonts: &mut [Font; FONT_COUNT],
    asset_pack: &Pack,
) -> bool {
    let the_window_has_pixels = frame_size.x > 0 && frame_size.y > 0;
    let pixel_format = determine_pixel_format_based_on_texture_format(font_page_format);
    let mut result = false;
    for font in fonts.iter_mut() {
        let font_description = font.description;
        let Some(font_page) = font.page.as_mut() else {
            continue;
        };

        let mut texels_per_unit: f32 = 1.0;
        if font_description.drawn_at_the_resolution_of_the_frame {
            if !the_window_has_pixels {
                continue;
            }

            let scale_of_the_frame = (frame_size.x as f32 / projection_size.x as f32)
                .min(frame_size.y as f32 / projection_size.y as f32);

            texels_per_unit = scale_of_the_frame;
        }

        #[expect(
            clippy::float_cmp,
            reason = "the scale of a font page is compared exactly, as in the Odin code"
        )]
        let the_page_has_the_scale = font_page.texels_per_unit == texels_per_unit;
        if font_page.surface.is_some() && the_page_has_the_scale {
            continue;
        }

        if font_page.surface.is_some() {
            tracing::debug!(
                "dimpact_chill_game | the font page of {} is built again at {texels_per_unit} texels per unit for a window of {} by {} pixels",
                font_description.path,
                frame_size.x,
                frame_size.y
            );
            *font_page = FontPage::default();
        }

        let Some(font_page_built) = build_font_page(
            font_description,
            texels_per_unit,
            pixel_format,
            font_page_width,
            font_page_padding,
            font_page_leading,
            asset_pack,
        ) else {
            continue;
        };

        *font_page = font_page_built;
        result = true;
    }

    result
}

/// Builds the font pages of the fonts at the size the window has in pixels at the set-up.
///
/// Returns whether every font page is built; the fonts keep no page when one could not be built.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the size without a window"
)]
pub(crate) fn build_font_pages_at_set_up(
    projection_size: IVec2,
    font_page_format: wgpu::TextureFormat,
    font_page_width: i32,
    font_page_padding: i32,
    font_page_leading: f32,
    fonts: &mut [Font; FONT_COUNT],
    window: Option<&Window>,
    window_size_without_window: IVec2,
    asset_pack: &Pack,
) -> bool {
    let mut result = fonts.clone();
    for font in &mut result {
        font.page = Some(FontPage::default());
    }
    let frame_size_at_the_start = read_pixel_size_of_window(window, window_size_without_window);
    if (frame_size_at_the_start.x <= 0 || frame_size_at_the_start.y <= 0)
        && result
            .iter()
            .any(|font| font.description.drawn_at_the_resolution_of_the_frame)
    {
        tracing::error!(
            "dimpact_chill_game | the window has no pixels at set-up, the fonts drawn at the resolution of the frame are not built: {} by {}",
            frame_size_at_the_start.x,
            frame_size_at_the_start.y
        );
    }

    let _font_pages_built = build_font_pages_at_scale_of_window(
        frame_size_at_the_start,
        projection_size,
        font_page_format,
        font_page_width,
        font_page_padding,
        font_page_leading,
        &mut result,
        asset_pack,
    );

    let every_font_page_built = result.iter().all(|font| {
        font.page
            .as_ref()
            .is_some_and(|font_page| font_page.surface.is_some())
    });
    if !every_font_page_built {
        return false;
    }

    *fonts = result;
    true
}

/// The layer of the atlas in the texture array: the first layer, before the font pages and the
/// logos.
pub(crate) const ATLAS_INDEX: u32 = 0;

/// Returns the atlas layer of a font: the layers after the atlas.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "a game has a few fonts and logos, far below the size where u32 overflows"
)]
pub(crate) const fn calculate_atlas_index_of_font(font_id: FontId) -> u32 {
    ATLAS_INDEX + 1 + font_id.0 as u32
}

/// Returns the atlas layer of a logo: the layers after the atlas and the fonts.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "a game has a few fonts and logos, far below the size where u32 overflows"
)]
pub(crate) const fn calculate_atlas_index_of_logo(logo_id: LogoId) -> u32 {
    ATLAS_INDEX + 1 + (FONT_COUNT + logo_id.0) as u32
}

/// Returns the corner of a destination turned around its origin by a rotation in degrees.
#[must_use]
pub(crate) fn calculate_corner_of_turned_destination(
    dest: FRect,
    origin: Vec2,
    rotation: f32,
) -> Vec2 {
    let corner = Vec2::new(dest.x, dest.y) - origin;
    if rotation == 0.0 {
        return corner;
    }

    let half_size = Vec2::new(dest.w, dest.h) * 0.5;
    let center =
        Vec2::new(dest.x, dest.y) + Mat2::from_angle(rotation.to_radians()) * (half_size - origin);

    center - half_size
}

/// Returns the rectangle of a beating collider: its size at the progress of the beat, centered in
/// the collider.
#[must_use]
pub(crate) fn calculate_frect_of_beating_collider(frect: FRect, progress: f32) -> FRect {
    let size = Vec2::new(
        calculate_size_of_beating_sprite(frect.w, progress),
        calculate_size_of_beating_sprite(frect.h, progress),
    );
    let place_that_centers_the_size_in_the_frect =
        calculate_place_that_centers_size_in_frect(frect, size);

    FRect::new(
        place_that_centers_the_size_in_the_frect.x,
        place_that_centers_the_size_in_the_frect.y,
        size.x,
        size.y,
    )
}

/// Returns the rectangle of the whole projection.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "the projection is far below the size where f32 loses whole pixels"
)]
pub(crate) fn calculate_frect_of_screen(projection_size: IVec2) -> FRect {
    FRect::new(0.0, 0.0, projection_size.x as f32, projection_size.y as f32)
}

/// Returns the place between the last tick and this one by alpha, or the place of this tick when
/// it jumped further than the distance.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "the places of the world are far below the size where f32 loses whole units"
)]
pub(crate) fn calculate_place_between_ticks(
    place_previous: IVec2,
    place: IVec2,
    alpha: f32,
    distance_max: i32,
) -> Vec2 {
    let distance = place - place_previous;
    if distance.x.abs() > distance_max || distance.y.abs() > distance_max {
        return Vec2::new(place.x as f32, place.y as f32);
    }

    Vec2::new(
        calculate_lerp(place_previous.x as f32, place.x as f32, alpha),
        calculate_lerp(place_previous.y as f32, place.y as f32, alpha),
    )
}

/// Returns where a button of an end screen lies: centered, one spacing below the middle of the
/// screen.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "the projection is far below the size where f32 loses whole pixels"
)]
pub(crate) fn calculate_place_of_button_of_end_screen(
    button_index: usize,
    button_text: &str,
    menu_item_spacing: f32,
    fonts: &[Font; FONT_COUNT],
    projection_size: IVec2,
) -> FRect {
    let size_of_the_text = calculate_size_of_text(TEXT_FONT_ID, button_text, fonts);

    calculate_place_of_menu_item(
        button_index,
        size_of_the_text,
        projection_size,
        (projection_size.y as f32 - size_of_the_text.y) / 2.0 + menu_item_spacing,
        menu_item_spacing,
    )
}

/// Returns where an item of a menu lies: centered, one spacing below the item before it.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "the projection and the items are far below the size where f32 loses whole pixels"
)]
#[expect(
    clippy::suboptimal_flops,
    reason = "the Odin procedure rounds the product before the sum, which a fused multiply-add does not"
)]
pub(crate) fn calculate_place_of_menu_item(
    item_index: usize,
    text_size: Vec2,
    projection_size: IVec2,
    first_item_y: f32,
    item_spacing: f32,
) -> FRect {
    FRect::new(
        (projection_size.x as f32 - text_size.x) / 2.0,
        first_item_y + item_index as f32 * item_spacing,
        text_size.x,
        text_size.y,
    )
}

/// Returns a place rounded to the texels of a font page.
#[must_use]
pub(crate) fn calculate_place_on_texels_of_font(
    place: Vec2,
    font_id: FontId,
    fonts: &[Font; FONT_COUNT],
) -> Vec2 {
    let texels_per_unit = fonts
        .get(font_id.0)
        .and_then(|font| font.page.as_ref())
        .map_or(0.0, |font_page| font_page.texels_per_unit);

    (place * texels_per_unit).round() / texels_per_unit
}

/// Returns the place that centers a size in a rectangle.
#[must_use]
pub(crate) fn calculate_place_that_centers_size_in_frect(frect: FRect, size: Vec2) -> Vec2 {
    Vec2::new(
        frect.x + (frect.w - size.x) / 2.0,
        frect.y + (frect.h - size.y) / 2.0,
    )
}

/// Returns the answers of the quit question with where their buttons lie, below each other from
/// the middle of the screen.
#[must_use]
pub(crate) fn calculate_places_of_buttons_of_quit_question(
    quit_choices: [QuitChoice; QUIT_CHOICE_KIND_COUNT],
    menu_item_spacing: f32,
    fonts: &[Font; FONT_COUNT],
    projection_size: IVec2,
) -> [QuitChoice; QUIT_CHOICE_KIND_COUNT] {
    QUIT_CHOICE_KINDS.map(|quit_choice_kind| {
        let quit_choice = *read_of_quit_choice_kind(&quit_choices, quit_choice_kind);
        QuitChoice {
            place: calculate_place_of_button_of_end_screen(
                calculate_index_of_quit_choice(quit_choice_kind),
                quit_choice.text,
                menu_item_spacing,
                fonts,
                projection_size,
            ),
            ..quit_choice
        }
    })
}

/// Returns the items of the menu of the startup scene with where they lie.
#[must_use]
pub(crate) fn calculate_places_of_menu_choices(
    startup_look: SceneStartupLook,
    menu_first_item_y: f32,
    menu_item_spacing: f32,
    fonts: &[Font; FONT_COUNT],
    projection_size: IVec2,
) -> [MenuChoice; MENU_CHOICE_KIND_COUNT] {
    MENU_CHOICE_KINDS.map(|menu_choice_kind| {
        let menu_choice = *read_of_menu_choice_kind(&startup_look.menu_choices, menu_choice_kind);
        let text_size = calculate_size_of_text(TEXT_FONT_ID, menu_choice.text, fonts);
        MenuChoice {
            place: calculate_place_of_menu_item(
                calculate_index_of_menu_choice(menu_choice_kind),
                text_size,
                projection_size,
                menu_first_item_y,
                menu_item_spacing,
            ),
            ..menu_choice
        }
    })
}

/// Returns the progress of a beat of an animation at a tick: up from 0 to 1 in the first half and
/// down again in the second.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "the ticks of an animation are a few dozen"
)]
pub(crate) fn calculate_progress_of_animation(animation_tick: i32, animation_ticks: i32) -> f32 {
    let half = animation_ticks / 2;
    let mut animation_tick = animation_tick;
    if animation_tick > half {
        animation_tick = animation_ticks - animation_tick;
    }

    animation_tick as f32 / half as f32
}

/// Returns the size of a beating sprite at the progress of its beat.
#[must_use]
pub(crate) fn calculate_size_of_beating_sprite(size: f32, progress: f32) -> f32 {
    const LARGEST: f32 = 1.15;
    const SMALLEST: f32 = 0.75;
    size * calculate_lerp(SMALLEST, LARGEST, progress)
}

/// Returns the size of a line of text in units of the projection: the advances of its glyphs and
/// the height of a line.
#[must_use]
pub(crate) fn calculate_size_of_text(
    font_id: FontId,
    text: &str,
    fonts: &[Font; FONT_COUNT],
) -> Vec2 {
    let Some(font_page) = fonts.get(font_id.0).and_then(|font| font.page.as_ref()) else {
        return Vec2::new(0.0, 0.0);
    };

    let mut width: f32 = 0.0;
    for character in text.bytes() {
        let Some(glyph) = read_glyph_of_byte(&font_page.glyphs, character) else {
            continue;
        };

        width += glyph.advance / font_page.texels_per_unit;
    }

    Vec2::new(width, font_page.line_height / font_page.texels_per_unit)
}

/// Returns the tilt in degrees of the player who walks: a wiggle every two tiles.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "the size of a tile is far below the size where f32 loses whole units"
)]
pub(crate) fn calculate_tilt_of_walking_player(corner: Vec2) -> f32 {
    let tiles_walked = (corner.x + corner.y) / TILE_SIZE as f32;

    const PLAYER_TILES_PER_WIGGLE: f32 = 2.0;
    const PLAYER_TILT_MAX_DEGREES: f32 = 8.0;
    (tiles_walked / PLAYER_TILES_PER_WIGGLE * std::f32::consts::TAU).sin() * PLAYER_TILT_MAX_DEGREES
}

/// Returns the matrix from the world to the screen under a camera.
#[must_use]
pub(crate) fn calculate_view_projection(camera: Camera2D, projection: Mat4) -> Mat4 {
    projection * get_camera_matrix_2d(camera)
}

/// Returns the value between two values at a share, as `math.lerp` of the Odin code:
/// `a*(1-t) + b*t`, rounded after each step and not fused.
#[must_use]
#[expect(
    clippy::suboptimal_flops,
    reason = "math.lerp of the Odin code rounds each product, which a fused multiply-add does not"
)]
pub(crate) fn calculate_lerp(first: f32, second: f32, share: f32) -> f32 {
    first * (1.0 - share) + second * share
}

/// Empties the lists of the sprites of a frame and the uniform data of the post pipeline.
pub(crate) fn clear_lists_of_renderer(
    world_sprites: &mut Vec<SpriteInstance>,
    post_frames: &mut Vec<SpriteInstance>,
    post_pipeline: &mut PostPipeline,
    overlay_sprites: &mut Vec<SpriteInstance>,
    ui_sprites: &mut Vec<SpriteInstance>,
) {
    world_sprites.clear();
    post_frames.clear();
    *post_pipeline = PostPipeline::default();
    overlay_sprites.clear();
    ui_sprites.clear();
}

/// Creates the GPU pipeline that draws sprites on the unit quad with a vertex and a fragment
/// shader of the pack, blended over what is drawn.
///
/// Returns `None` when a shader is not in the pack or the GPU refused the pipeline.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the bind group layouts wgpu needs"
)]
pub(crate) fn create_quad_pipeline(
    gpu_device: &Gpu,
    name: &str,
    vertex_shader_file: &str,
    fragment_shader_file: &str,
    vertex_inputs: SpriteVertexInputs,
    color_target_format: wgpu::TextureFormat,
    asset_pack: &Pack,
    uniform_bind_group_layout: &wgpu::BindGroupLayout,
    bindings: &BindingsOfRenderer,
) -> Option<wgpu::RenderPipeline> {
    let vertex_shader = create_shader_from_file(gpu_device, vertex_shader_file, asset_pack)?;
    let fragment_shader = create_shader_from_file(gpu_device, fragment_shader_file, asset_pack)?;

    let pipeline_layout =
        gpu_device
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(name),
                bind_group_layouts: &[
                    Some(uniform_bind_group_layout),
                    Some(&bindings.texture_bind_group_layout),
                ],
                immediate_size: 0,
            });

    let sprite_vertex_layout = create_sprite_vertex_layout(vertex_inputs);
    let [quad_description, instance_description] = sprite_vertex_layout.buffer_descriptions;
    let quad_attributes = sprite_vertex_layout.wgpu_attributes_of_slot(QUAD_VERTEX_BUFFER_SLOT);
    let instance_attributes =
        sprite_vertex_layout.wgpu_attributes_of_slot(SPRITE_INSTANCE_BUFFER_SLOT);
    let vertex_buffers = [
        Some(wgpu::VertexBufferLayout {
            array_stride: quad_description.pitch,
            step_mode: quad_description.input_rate,
            attributes: &quad_attributes,
        }),
        Some(wgpu::VertexBufferLayout {
            array_stride: instance_description.pitch,
            step_mode: instance_description.input_rate,
            attributes: &instance_attributes,
        }),
    ];

    let error_scope = gpu_device
        .device
        .push_error_scope(wgpu::ErrorFilter::Validation);

    const ALPHA_BLEND_COMPONENT: wgpu::BlendComponent = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::SrcAlpha,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    };
    const ALPHA_BLEND_STATE: wgpu::BlendState = wgpu::BlendState {
        color: ALPHA_BLEND_COMPONENT,
        alpha: ALPHA_BLEND_COMPONENT,
    };
    let result = gpu_device
        .device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(name),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &vertex_shader,
                entry_point: Some("main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &vertex_buffers,
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &fragment_shader,
                entry_point: Some("main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_target_format,
                    blend: Some(ALPHA_BLEND_STATE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
    if let Some(error) = futures_lite::future::block_on(error_scope.pop()) {
        tracing::error!(
            "dimpact_chill_game | the graphics pipeline {name} could not be created: {error}"
        );
        return None;
    }

    Some(result)
}

/// Creates the sampler of the atlases and the frame texture.
#[must_use]
#[expect(
    clippy::unnecessary_wraps,
    reason = "the Odin procedure returns a Maybe, as SDL can refuse the sampler"
)]
pub(crate) fn create_sampler(gpu_device: &Gpu) -> Option<wgpu::Sampler> {
    let result = gpu_device.device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("dimpact_chill_game sampler"),
        address_mode_u: SAMPLER_ADDRESS_MODE,
        address_mode_v: SAMPLER_ADDRESS_MODE,
        address_mode_w: SAMPLER_ADDRESS_MODE,
        mag_filter: SAMPLER_FILTER,
        min_filter: SAMPLER_FILTER,
        mipmap_filter: SAMPLER_MIPMAP_MODE,
        ..wgpu::SamplerDescriptor::default()
    });

    Some(result)
}

/// Creates a GPU shader from the WGSL text of a shader in the pack.
///
/// Returns `None` when the pack does not hold the shader, it holds no code or the GPU refused it.
#[must_use]
pub(crate) fn create_shader_from_file(
    gpu_device: &Gpu,
    file: &str,
    asset_pack: &Pack,
) -> Option<wgpu::ShaderModule> {
    const SHADER_DIRECTORY: &str = "shaders";
    let path = format!("{SHADER_DIRECTORY}/{file}{SHADER_BINARY_EXTENSION}");
    let bytes_shader = load_code_shader(&path, asset_pack)?;
    if bytes_shader.is_empty() {
        tracing::error!("dimpact_chill_game | the shader {path} has no code");
        return None;
    }

    let name = format!("dimpact_chill_game {file}");
    let Ok(shader_code) = String::from_utf8(bytes_shader) else {
        tracing::error!("dimpact_chill_game | the shader {name} is not UTF-8 text");
        return None;
    };

    let error_scope = gpu_device
        .device
        .push_error_scope(wgpu::ErrorFilter::Validation);
    let result = gpu_device
        .device
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(&name),
            source: wgpu::ShaderSource::Wgsl(shader_code.into()),
        });
    if let Some(error) = futures_lite::future::block_on(error_scope.pop()) {
        tracing::error!("dimpact_chill_game | the shader {name} could not be created: {error}");
        return None;
    }

    Some(result)
}

/// What the events of winit are handed to while the window opens: the window is created when
/// winit resumes, and the events of the window go to the window events, which read them in the
/// first frame.
struct WindowOpening<'a> {
    /// The attributes of the window to create when winit resumes.
    attributes_of_the_window: Option<WindowAttributes>,
    /// The window winit created, or why it could not.
    window: Option<Result<Arc<Window>, OsError>>,
    /// The window events the events of the window go to.
    window_events: &'a mut WindowEvents,
}

impl ApplicationHandler for WindowOpening<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(attributes_of_the_window) = self.attributes_of_the_window.take() {
            self.window = Some(
                event_loop
                    .create_window(attributes_of_the_window)
                    .map(Arc::new),
            );
        }
    }

    fn window_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        self.window_events.events.push(event);
    }
}

/// Opens the window of the game in the middle of the screen and in front of the other windows:
/// the event loop opens it while its events are pumped.
///
/// Returns `None` when the window could not be created.
#[must_use]
pub(crate) fn create_window(
    event_loop: &mut EventLoop<()>,
    window_events: &mut WindowEvents,
    title: &str,
    game_version: &str,
) -> Option<Arc<Window>> {
    let window_title = format!("{title} {game_version}");
    let (Ok(width), Ok(height)) = (u32::try_from(WINDOW_SIZE.x), u32::try_from(WINDOW_SIZE.y))
    else {
        return None;
    };

    let mut window_opening = WindowOpening {
        attributes_of_the_window: Some(
            Window::default_attributes()
                .with_title(window_title)
                .with_inner_size(PhysicalSize::new(width, height))
                .with_resizable(WINDOW_IS_RESIZABLE),
        ),
        window: None,
        window_events,
    };
    while window_opening.window.is_none() {
        let status = event_loop.pump_app_events(Some(Duration::ZERO), &mut window_opening);
        if !matches!(status, PumpStatus::Continue) {
            tracing::error!("dimpact_chill_game | the window could not be created: winit stopped");
            return None;
        }
    }

    let result = match window_opening.window {
        Some(Ok(window)) => window,
        Some(Err(window_error)) => {
            tracing::error!("dimpact_chill_game | the window could not be created: {window_error}");
            return None;
        }
        None => return None,
    };

    if let Some(monitor) = result.current_monitor() {
        let size_of_the_monitor = monitor.size();
        let size_of_the_window = result.outer_size();
        let place_of_the_monitor = monitor.position();
        let centered = |monitor_size: u32, window_size: u32| {
            i32::try_from(monitor_size.saturating_sub(window_size) / 2).unwrap_or(0)
        };
        result.set_outer_position(winit::dpi::PhysicalPosition::new(
            place_of_the_monitor.x + centered(size_of_the_monitor.width, size_of_the_window.width),
            place_of_the_monitor.y
                + centered(size_of_the_monitor.height, size_of_the_window.height),
        ));
    } else {
        tracing::warn!(
            "dimpact_chill_game | the position of the window could not be set: it is on no monitor"
        );
    }

    result.focus_window();

    if result.is_minimized() == Some(true) {
        result.set_minimized(false);
    }

    Some(result)
}

/// Returns the render configuration of dimpact chill game before its window and its GPU exist:
/// the two fonts, the look of the screens and the projection, which maps the depth between 0 and
/// 1 as wgpu clips it.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "the projection is far below the size where f32 loses whole pixels"
)]
pub(crate) fn describe_graphics<'gpu>() -> RenderConfiguration<'gpu> {
    let mut descriptions_of_the_fonts = [FontDescription::default(); FONT_COUNT];

    const PATH_OF_THE_FONT: &str = "fonts/pixantiqua.ttf";
    if let Some(description_of_the_text) = descriptions_of_the_fonts.get_mut(TEXT_FONT_ID.0) {
        *description_of_the_text = FontDescription::new(PATH_OF_THE_FONT, 12.0, false);
    }
    if let Some(description_of_the_hud) = descriptions_of_the_fonts.get_mut(HUD_FONT_ID.0) {
        const HUD_FONT_SIZE: f32 = 6.0;
        *description_of_the_hud = FontDescription::new(PATH_OF_THE_FONT, HUD_FONT_SIZE, true);
    }

    let mut result = create_render_configuration_of_dimpact_chill_game(descriptions_of_the_fonts);

    const DEPTH_OFFSET: f32 = 1.0;
    const DEPTH_SCALE: f32 = 0.02;
    result.projection = glam::camera::rh::proj::directx::orthographic(
        0.0,
        result.projection_size.x as f32,
        result.projection_size.y as f32,
        0.0,
        -1.0,
        1.0,
    ) * Mat4::from_scale(Vec3::new(1.0, 1.0, DEPTH_SCALE))
        * Mat4::from_translation(Vec3::new(0.0, 0.0, DEPTH_OFFSET));

    result
}

/// Draws the last frame of the debug interface onto the final frame texture while it shows.
pub(crate) fn draw_debug_interface_pass(
    frame_targets: &mut FrameTargets,
    debug_interface_shown: bool,
    gpu_device: &Gpu,
    debug_info: &mut DebugInfo,
) {
    if !debug_interface_shown {
        return;
    }

    let Some(interface) = debug_info.interface.as_mut() else {
        return;
    };
    let Some(draw_data) = interface.draw_data.take() else {
        return;
    };

    for (id, image_delta) in &draw_data.textures_set {
        interface
            .renderer
            .update_texture(&gpu_device.device, &gpu_device.queue, *id, image_delta);
    }

    let command_buffers_of_the_interface = interface.renderer.update_buffers(
        &gpu_device.device,
        &gpu_device.queue,
        &mut frame_targets.command_buffer,
        &draw_data.primitives,
        &draw_data.screen_descriptor,
    );
    if !command_buffers_of_the_interface.is_empty() {
        let _submission = gpu_device.queue.submit(command_buffers_of_the_interface);
    }

    render_debug_interface(frame_targets, &interface.renderer, &draw_data);

    for id in &draw_data.textures_free {
        interface.renderer.free_texture(id);
    }
}

/// Draws the shapes of the last frame of the debug interface onto the final frame texture in a
/// render pass of its own, which ends when the shapes are drawn.
fn render_debug_interface(
    frame_targets: &mut FrameTargets,
    renderer: &egui_wgpu::Renderer,
    draw_data: &DebugDrawData,
) {
    let mut debug_interface_pass = frame_targets
        .command_buffer
        .begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("dimpact_chill_game debug interface"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &frame_targets.output_texture,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        })
        .forget_lifetime();
    renderer.render(
        &mut debug_interface_pass,
        &draw_data.primitives,
        &draw_data.screen_descriptor,
    );
}

/// Adds an end screen: a message in the middle of the view and a button, both outlined.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn draw_end_screen(
    instances: &mut Vec<SpriteInstance>,
    background_color: FColor,
    marked_color: FColor,
    message: &str,
    button_text: &str,
    place_of_the_button: FRect,
    view: FRect,
    fonts: &[Font; FONT_COUNT],
    layer_size: IVec2,
) {
    draw_message_in_middle_of_view(
        instances,
        message,
        background_color,
        view,
        fonts,
        layer_size,
    );
    draw_text_with_an_outline(
        instances,
        Vec2::new(place_of_the_button.x, place_of_the_button.y),
        marked_color,
        background_color,
        button_text,
        TEXT_FONT_ID,
        fonts,
        layer_size,
    );
}

/// Adds a message, outlined, in the middle of a view.
pub(crate) fn draw_message_in_middle_of_view(
    instances: &mut Vec<SpriteInstance>,
    text: &str,
    outline_color: FColor,
    view: FRect,
    fonts: &[Font; FONT_COUNT],
    layer_size: IVec2,
) {
    let size_of_the_text = calculate_size_of_text(TEXT_FONT_ID, text, fonts);
    draw_text_with_an_outline(
        instances,
        calculate_place_that_centers_size_in_frect(view, size_of_the_text),
        NO_TINT_COLOR,
        outline_color,
        text,
        TEXT_FONT_ID,
        fonts,
        layer_size,
    );
}

/// Draws the sprites of the overlay over the final frame texture.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the GPU and the bindings wgpu needs"
)]
pub(crate) fn draw_overlay_pass(
    frame_targets: &mut FrameTargets,
    overlay: &OverlayPass,
    quad_geometry: Option<&QuadGeometry>,
    atlas_texture: Option<&wgpu::Texture>,
    sampler: Option<&wgpu::Sampler>,
    background_color: FColor,
    sprites_uploaded: bool,
    gpu_device: &Gpu,
    bindings: Option<&BindingsOfRenderer>,
) {
    if !sprites_uploaded || overlay.sprites.is_empty() {
        return;
    }

    let (Some(bindings), Some(atlas_texture), Some(sampler)) = (bindings, atlas_texture, sampler)
    else {
        return;
    };
    let uniform_slot = read_uniform_slot(bindings, UniformSlotKind::Overlay);
    let binding = create_texture_bind_group(
        gpu_device,
        &bindings.texture_bind_group_layout,
        atlas_texture,
        sampler,
        "dimpact_chill_game atlas array",
    );
    let mut overlay_pass = begin_render_pass_with_view(
        &mut frame_targets.command_buffer,
        &frame_targets.output_texture,
        LoadOpKind::Load,
        background_color,
        bytemuck::bytes_of(&overlay.pipeline.vertex_shader),
        uniform_slot,
        gpu_device,
    );

    draw_quads_of_list(
        &mut overlay_pass,
        quad_geometry,
        overlay.render_pipeline.as_ref(),
        &binding,
        uniform_slot,
        overlay.sprites_buffer.buffer.as_ref(),
        overlay.sprites.len(),
    );
}

/// Draws the frames of the frame texture, shaken, into the final frame texture, which it clears
/// first.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the GPU and the bindings wgpu needs"
)]
pub(crate) fn draw_post_pass(
    frame_targets: &mut FrameTargets,
    post: &PostPass,
    quad_geometry: Option<&QuadGeometry>,
    world_target: Option<&wgpu::Texture>,
    sampler: Option<&wgpu::Sampler>,
    background_color: FColor,
    frames_uploaded: bool,
    gpu_device: &Gpu,
    bindings: Option<&BindingsOfRenderer>,
) {
    let uniform_slot =
        bindings.and_then(|bindings| read_uniform_slot(bindings, UniformSlotKind::Post));
    let binding = match (bindings, world_target, sampler) {
        (Some(bindings), Some(world_target), Some(sampler)) => Some(create_texture_bind_group(
            gpu_device,
            &bindings.texture_bind_group_layout,
            world_target,
            sampler,
            "dimpact_chill_game frame texture",
        )),
        _ => None,
    };
    let mut post_pass = begin_render_pass_with_view(
        &mut frame_targets.command_buffer,
        &frame_targets.output_texture,
        LoadOpKind::Clear,
        background_color,
        bytemuck::bytes_of(&post.pipeline.vertex_shader),
        uniform_slot,
        gpu_device,
    );

    if let Some(binding) = binding
        && frames_uploaded
        && !post.frames.is_empty()
    {
        draw_quads_of_list(
            &mut post_pass,
            quad_geometry,
            post.render_pipeline.as_ref(),
            &binding,
            uniform_slot,
            post.frames_buffer.buffer.as_ref(),
            post.frames.len(),
        );
    }
}

/// Draws the instances of a list on the unit quad with a pipeline, a texture and the uniform
/// block of a slot.
pub(crate) fn draw_quads_of_list(
    render_pass: &mut wgpu::RenderPass<'_>,
    quad_geometry: Option<&QuadGeometry>,
    pipeline: Option<&wgpu::RenderPipeline>,
    binding: &wgpu::BindGroup,
    uniform_slot: Option<&UniformSlot>,
    instance_buffer: Option<&wgpu::Buffer>,
    instance_count: usize,
) {
    let (Some(pipeline), Some(quad_geometry), Some(uniform_slot), Some(instance_buffer)) =
        (pipeline, quad_geometry, uniform_slot, instance_buffer)
    else {
        return;
    };
    let (Ok(index_count), Ok(instance_count)) = (
        u32::try_from(QUAD_INDEX_COUNT),
        u32::try_from(instance_count),
    ) else {
        return;
    };

    render_pass.set_pipeline(pipeline);
    render_pass.set_bind_group(0, &uniform_slot.bind_group, &[]);
    render_pass.set_bind_group(1, binding, &[]);
    bind_quad_and_instances(render_pass, quad_geometry, instance_buffer);
    render_pass.draw_indexed(0..index_count, 0, 0..instance_count);
}

/// Adds the glyphs of a line of text at a size from a position to a list.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn draw_text_ex(
    instances: &mut Vec<SpriteInstance>,
    font_id: FontId,
    text: &str,
    position: Vec2,
    font_size: f32,
    tint: FColor,
    fonts: &[Font; FONT_COUNT],
    layer_size: IVec2,
) {
    let Some(font_page) = fonts.get(font_id.0).and_then(|font| font.page.as_ref()) else {
        return;
    };
    if font_page.texels_per_unit <= 0.0 {
        return;
    }

    let size_of_the_font = fonts
        .get(font_id.0)
        .map_or(0.0, |font| font.description.size);

    let texels_per_unit = font_page.texels_per_unit * size_of_the_font / font_size;
    let mut pen_x = position.x;
    for character in text.bytes() {
        let Some(glyph) = read_glyph_of_byte(&font_page.glyphs, character) else {
            continue;
        };

        draw_texture_dest(
            instances,
            calculate_atlas_index_of_font(font_id),
            layer_size,
            glyph.page,
            FRect::new(
                pen_x + glyph.offset.x / texels_per_unit,
                position.y + glyph.offset.y / texels_per_unit,
                glyph.page.w / texels_per_unit,
                glyph.page.h / texels_per_unit,
            ),
            tint,
        );
        pen_x += glyph.advance / texels_per_unit;
    }
}

/// Adds a line of text with an outline of one unit around it.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn draw_text_with_an_outline(
    instances: &mut Vec<SpriteInstance>,
    position: Vec2,
    color: FColor,
    outline_color: FColor,
    text: &str,
    font_id: FontId,
    fonts: &[Font; FONT_COUNT],
    layer_size: IVec2,
) {
    let size_of_the_font = fonts
        .get(font_id.0)
        .map_or(0.0, |font| font.description.size);

    const OUTLINE_DIRECTIONS: [Vec2; 8] = [
        Vec2::new(-1.0, -1.0),
        Vec2::new(0.0, -1.0),
        Vec2::new(1.0, -1.0),
        Vec2::new(-1.0, 0.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(-1.0, 1.0),
        Vec2::new(0.0, 1.0),
        Vec2::new(1.0, 1.0),
    ];
    for direction in OUTLINE_DIRECTIONS {
        const OUTLINE_WIDTH: f32 = 1.0;
        draw_text_ex(
            instances,
            font_id,
            text,
            position + direction * OUTLINE_WIDTH,
            size_of_the_font,
            outline_color,
            fonts,
            layer_size,
        );
    }

    draw_text_ex(
        instances,
        font_id,
        text,
        position,
        size_of_the_font,
        color,
        fonts,
        layer_size,
    );
}

/// Adds a rectangle of an atlas layer drawn over a destination to a list.
pub(crate) fn draw_texture_dest(
    instances: &mut Vec<SpriteInstance>,
    atlas_index: u32,
    texture_size: IVec2,
    source: FRect,
    dest: FRect,
    tint: FColor,
) {
    if dest.w <= 0.0 || dest.h <= 0.0 {
        return;
    }

    let sprite_instance =
        create_sprite_instance_from_page(source, texture_size, dest, 0.0, tint, atlas_index);

    instances.push(sprite_instance);
}

/// Adds a logo at a position and a scale to a list.
#[expect(
    clippy::cast_precision_loss,
    reason = "the size of a logo is a few hundred pixels"
)]
pub(crate) fn draw_texture_ex(
    instances: &mut Vec<SpriteInstance>,
    logo_id: LogoId,
    position: Vec2,
    scale: f32,
    tint: FColor,
    logos: &[Logo; LOGO_MAX],
    layer_size: IVec2,
) {
    let size_of_the_logo = logos.get(logo_id.0).map_or(IVec2::ZERO, |logo| logo.size);
    draw_texture_dest(
        instances,
        calculate_atlas_index_of_logo(logo_id),
        layer_size,
        FRect::new(
            0.0,
            0.0,
            size_of_the_logo.x as f32,
            size_of_the_logo.y as f32,
        ),
        FRect::new(
            position.x,
            position.y,
            size_of_the_logo.x as f32 * scale,
            size_of_the_logo.y as f32 * scale,
        ),
        tint,
    );
}

/// An edge between the pieces of an n-patch: where it lies in the destination and in the atlas.
#[derive(Clone, Copy, Debug)]
struct EdgeOfNPatch {
    /// Where the edge lies from the corner of the destination.
    dest: f32,
    /// Where the edge lies in the atlas.
    source: f32,
}

/// Adds a rectangle of an atlas layer drawn as nine pieces over a destination: the borders keep
/// their size, unless the destination is too small for them.
#[expect(
    clippy::cast_precision_loss,
    reason = "the borders of an n-patch are a few texels"
)]
pub(crate) fn draw_texture_n_patch(
    instances: &mut Vec<SpriteInstance>,
    atlas_index: u32,
    texture_size: IVec2,
    n_patch_info: NPatchInfo,
    dest: FRect,
    tint: FColor,
) {
    if dest.w <= 0.0 || dest.h <= 0.0 {
        return;
    }

    let mut left = n_patch_info.left as f32;
    let mut top = n_patch_info.top as f32;
    let mut right = n_patch_info.right as f32;
    let mut bottom = n_patch_info.bottom as f32;
    let mut center_drawn = true;
    if dest.w <= left + right {
        center_drawn = false;
        left = left / (left + right) * dest.w;
        right = dest.w - left;
    }

    let mut middle_drawn = true;
    if dest.h <= top + bottom {
        middle_drawn = false;
        top = top / (top + bottom) * dest.h;
        bottom = dest.h - top;
    }

    let source = n_patch_info.source;
    let columns = [
        EdgeOfNPatch {
            dest: 0.0,
            source: source.x,
        },
        EdgeOfNPatch {
            dest: left,
            source: source.x + left,
        },
        EdgeOfNPatch {
            dest: dest.w - right,
            source: source.x + source.w - right,
        },
        EdgeOfNPatch {
            dest: dest.w,
            source: source.x + source.w,
        },
    ];
    let rows = [
        EdgeOfNPatch {
            dest: 0.0,
            source: source.y,
        },
        EdgeOfNPatch {
            dest: top,
            source: source.y + top,
        },
        EdgeOfNPatch {
            dest: dest.h - bottom,
            source: source.y + source.h - bottom,
        },
        EdgeOfNPatch {
            dest: dest.h,
            source: source.y + source.h,
        },
    ];
    for (row, edges_of_the_row) in rows.windows(2).enumerate() {
        if row == 1 && !middle_drawn {
            continue;
        }

        let &[top_edge, bottom_edge] = edges_of_the_row else {
            continue;
        };
        for (column, edges_of_the_column) in columns.windows(2).enumerate() {
            if column == 1 && !center_drawn {
                continue;
            }

            let &[left_edge, right_edge] = edges_of_the_column else {
                continue;
            };
            draw_texture_dest(
                instances,
                atlas_index,
                texture_size,
                FRect {
                    x: left_edge.source,
                    y: top_edge.source,
                    w: right_edge.source - left_edge.source,
                    h: bottom_edge.source - top_edge.source,
                },
                FRect {
                    x: dest.x + left_edge.dest,
                    y: dest.y + top_edge.dest,
                    w: right_edge.dest - left_edge.dest,
                    h: bottom_edge.dest - top_edge.dest,
                },
                tint,
            );
        }
    }
}

/// Adds a rectangle of an atlas layer drawn over a destination, turned around its origin by a
/// rotation in degrees, to a list.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure"
)]
pub(crate) fn draw_texture_pro(
    instances: &mut Vec<SpriteInstance>,
    atlas_index: u32,
    texture_size: IVec2,
    source: FRect,
    dest: FRect,
    origin: Vec2,
    rotation: f32,
    tint: FColor,
) {
    if dest.w <= 0.0 || dest.h <= 0.0 {
        return;
    }

    let corner = calculate_corner_of_turned_destination(dest, origin, rotation);
    let sprite_instance = create_sprite_instance_from_page(
        source,
        texture_size,
        FRect::new(corner.x, corner.y, dest.w, dest.h),
        rotation.to_radians(),
        tint,
        atlas_index,
    );

    instances.push(sprite_instance);
}

/// Adds a rectangle of an atlas layer drawn at its own size at a position to a list.
pub(crate) fn draw_texture_rec(
    instances: &mut Vec<SpriteInstance>,
    atlas_index: u32,
    texture_size: IVec2,
    source: FRect,
    position: Vec2,
    tint: FColor,
) {
    let sprite_instance = create_sprite_instance_from_page(
        source,
        texture_size,
        FRect {
            x: position.x,
            y: position.y,
            w: source.w,
            h: source.h,
        },
        0.0,
        tint,
        atlas_index,
    );

    instances.push(sprite_instance);
}

/// Adds the title of a screen, centered and made smaller when it does not fit the line.
#[expect(
    clippy::cast_precision_loss,
    reason = "the projection is far below the size where f32 loses whole pixels"
)]
#[expect(
    clippy::useless_let_if_seq,
    reason = "the values are set as the Odin procedure sets them"
)]
#[expect(
    clippy::suboptimal_flops,
    reason = "the Odin procedure rounds the product before the difference, which a fused multiply-add does not"
)]
pub(crate) fn draw_title_of_screen(
    instances: &mut Vec<SpriteInstance>,
    title: &str,
    title_y: f32,
    title_color: FColor,
    projection_size: IVec2,
    fonts: &[Font; FONT_COUNT],
    layer_size: IVec2,
) {
    let size_of_the_text = calculate_size_of_text(TEXT_FONT_ID, title, fonts);

    const TITLE_MARGIN: i32 = 8;
    let width_on_the_line = (projection_size.x - 2 * TITLE_MARGIN) as f32;
    let mut scale_that_fits_the_line: f32 = 1.0;
    if size_of_the_text.x > width_on_the_line {
        scale_that_fits_the_line = width_on_the_line / size_of_the_text.x;
    }
    let frect_of_the_title = FRect::new(
        (projection_size.x as f32 - size_of_the_text.x * scale_that_fits_the_line) / 2.0,
        title_y,
        size_of_the_text.x * scale_that_fits_the_line,
        size_of_the_text.y * scale_that_fits_the_line,
    );
    draw_text_ex(
        instances,
        TEXT_FONT_ID,
        title,
        Vec2::new(frect_of_the_title.x, frect_of_the_title.y),
        fonts
            .get(TEXT_FONT_ID.0)
            .map_or(0.0, |font| font.description.size)
            * scale_that_fits_the_line,
        title_color,
        fonts,
        layer_size,
    );
}

/// Draws the sprites of the interface into the final frame texture. A pass that clears draws even
/// without sprites.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the GPU and the bindings wgpu needs"
)]
pub(crate) fn draw_ui_pass(
    frame_targets: &mut FrameTargets,
    ui: &UiPass,
    quad_geometry: Option<&QuadGeometry>,
    atlas_texture: Option<&wgpu::Texture>,
    sampler: Option<&wgpu::Sampler>,
    background_color: FColor,
    load_op: LoadOpKind,
    sprites_uploaded: bool,
    gpu_device: &Gpu,
    bindings: Option<&BindingsOfRenderer>,
) {
    let sprites_drawn = sprites_uploaded && !ui.sprites.is_empty();
    if !sprites_drawn && load_op != LoadOpKind::Clear {
        return;
    }

    let uniform_slot =
        bindings.and_then(|bindings| read_uniform_slot(bindings, UniformSlotKind::Ui));
    let binding = match (bindings, atlas_texture, sampler) {
        (Some(bindings), Some(atlas_texture), Some(sampler)) => Some(create_texture_bind_group(
            gpu_device,
            &bindings.texture_bind_group_layout,
            atlas_texture,
            sampler,
            "dimpact_chill_game atlas array",
        )),
        _ => None,
    };
    let mut ui_pass = begin_render_pass_with_view(
        &mut frame_targets.command_buffer,
        &frame_targets.output_texture,
        load_op,
        background_color,
        bytemuck::bytes_of(&ui.pipeline.vertex_shader),
        uniform_slot,
        gpu_device,
    );

    if let Some(binding) = binding
        && sprites_drawn
    {
        draw_quads_of_list(
            &mut ui_pass,
            quad_geometry,
            ui.render_pipeline.as_ref(),
            &binding,
            uniform_slot,
            ui.sprites_buffer.buffer.as_ref(),
            ui.sprites.len(),
        );
    }
}

/// Draws the sprites of the world into the frame texture, which it clears first.
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the GPU and the bindings wgpu needs"
)]
pub(crate) fn draw_world_pass(
    command_buffer: &mut wgpu::CommandEncoder,
    world: &WorldPass,
    quad_geometry: Option<&QuadGeometry>,
    atlas_texture: Option<&wgpu::Texture>,
    sampler: Option<&wgpu::Sampler>,
    background_color: FColor,
    sprites_uploaded: bool,
    gpu_device: &Gpu,
    bindings: Option<&BindingsOfRenderer>,
) {
    let Some(world_target) = world.target.as_ref() else {
        return;
    };

    let world_target_view = world_target.create_view(&wgpu::TextureViewDescriptor::default());
    let uniform_slot =
        bindings.and_then(|bindings| read_uniform_slot(bindings, UniformSlotKind::World));
    let binding = match (bindings, atlas_texture, sampler) {
        (Some(bindings), Some(atlas_texture), Some(sampler)) => Some(create_texture_bind_group(
            gpu_device,
            &bindings.texture_bind_group_layout,
            atlas_texture,
            sampler,
            "dimpact_chill_game atlas array",
        )),
        _ => None,
    };
    let mut world_pass = begin_render_pass_with_view(
        command_buffer,
        &world_target_view,
        LoadOpKind::Clear,
        background_color,
        bytemuck::bytes_of(&world.pipeline.vertex_shader),
        uniform_slot,
        gpu_device,
    );

    if let Some(binding) = binding
        && sprites_uploaded
        && !world.sprites.is_empty()
    {
        draw_quads_of_list(
            &mut world_pass,
            quad_geometry,
            world.render_pipeline.as_ref(),
            &binding,
            uniform_slot,
            world.sprites_buffer.buffer.as_ref(),
            world.sprites.len(),
        );
    }
}

/// Copies the final frame texture onto the window when there is one, submits the commands of
/// the frame and presents it.
pub(crate) fn end_frame(
    mut frame_targets: FrameTargets,
    frame_size: IVec2,
    gpu_device: &Gpu,
    surface: Option<&SurfaceOfWindow>,
) {
    if let (Some(swapchain_texture), Some(surface_of_the_window)) =
        (&frame_targets.swapchain_texture, surface)
        && frame_size.x > 0
        && frame_size.y > 0
    {
        let swapchain_view = swapchain_texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        surface_of_the_window.blitter.copy(
            &gpu_device.device,
            &mut frame_targets.command_buffer,
            &frame_targets.output_texture,
            &swapchain_view,
        );
    }

    let _submission = gpu_device
        .queue
        .submit([frame_targets.command_buffer.finish()]);
    if let Some(swapchain_texture) = frame_targets.swapchain_texture {
        gpu_device.queue.present(swapchain_texture);
    }
}

/// Writes the uniform block of the vertex shader of a pipeline to the GPU buffer of its slot. The
/// fragment shaders read no uniform block.
pub(crate) fn push_shaders_of_pipeline(
    queue: &wgpu::Queue,
    uniform_slot: Option<&UniformSlot>,
    bytes_of_the_vertex_shader: &[u8],
) {
    let Some(uniform_slot) = uniform_slot else {
        return;
    };
    if bytes_of_the_vertex_shader.is_empty() {
        return;
    }

    queue.write_buffer(&uniform_slot.buffer, 0, bytes_of_the_vertex_shader);
}

/// Returns the glyph of a character, or `None` when the font pages do not hold it.
#[must_use]
pub(crate) fn read_glyph_of_byte(glyphs: &[Glyph], character: u8) -> Option<Glyph> {
    let character = u32::from(character);
    if !(FONT_GLYPH_FIRST..=FONT_GLYPH_LAST).contains(&character) {
        return None;
    }

    let index = usize::try_from(character - FONT_GLYPH_FIRST).ok()?;

    glyphs.get(index).copied()
}

/// Returns the uniform slot of a kind.
#[must_use]
pub(crate) fn read_uniform_slot(
    bindings: &BindingsOfRenderer,
    uniform_slot_kind: UniformSlotKind,
) -> Option<&UniformSlot> {
    bindings
        .uniform_slots
        .iter()
        .find(|uniform_slot| uniform_slot.kind == uniform_slot_kind)
}

/// Returns the size of the window in pixels, or without a window the size the game draws at.
#[must_use]
pub(crate) fn read_pixel_size_of_window(
    window: Option<&Window>,
    window_size_without_window: IVec2,
) -> IVec2 {
    window.map_or(window_size_without_window, |window| {
        let size = window.inner_size();
        IVec2::new(
            i32::try_from(size.width).unwrap_or(0),
            i32::try_from(size.height).unwrap_or(0),
        )
    })
}

/// Sets the icon of the window: the unbreakable wall of the atlas, scaled to 64 by 64 pixels with
/// the nearest texel and blended onto a transparent picture, as `SDL_BlitSurfaceScaled` of the
/// Odin code draws it.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the frame of a sprite is a few whole texels of the atlas, as the Odin code converts it"
)]
pub(crate) fn set_icon_of_window(window: &Window, atlas_surface: &image::RgbaImage) {
    const ICON_SPRITE: AtlasSpriteKind = AtlasSpriteKind::UnbreakableWall0;
    let frect_frame = frame_of_sprite(ICON_SPRITE);
    let rect_frame = [
        frect_frame.x as i32,
        frect_frame.y as i32,
        frect_frame.w as i32,
        frect_frame.h as i32,
    ];
    let [frame_x, frame_y, frame_w, frame_h] = rect_frame.map(|value| value.max(0) as u32);

    const ICON_SIZE: u32 = 64;
    let mut icon_surface = image::RgbaImage::new(ICON_SIZE, ICON_SIZE);
    for (x, y, pixel) in icon_surface.enumerate_pixels_mut() {
        let Some(source) = atlas_surface.get_pixel_checked(
            frame_x + x * frame_w / ICON_SIZE,
            frame_y + y * frame_h / ICON_SIZE,
        ) else {
            tracing::warn!(
                "dimpact_chill_game | drawing the {ICON_SPRITE:?} into the icon failed: its frame is outside the atlas"
            );
            return;
        };

        let alpha = u32::from(source.0[3]);
        let blend_onto_transparent =
            |channel: u8| u8::try_from((u32::from(channel) * alpha + 127) / 255).unwrap_or(u8::MAX);
        pixel.0 = [
            blend_onto_transparent(source.0[0]),
            blend_onto_transparent(source.0[1]),
            blend_onto_transparent(source.0[2]),
            source.0[3],
        ];
    }

    match winit::window::Icon::from_rgba(icon_surface.into_raw(), ICON_SIZE, ICON_SIZE) {
        Ok(icon) => window.set_window_icon(Some(icon)),
        Err(icon_error) => {
            tracing::warn!(
                "dimpact_chill_game | the icon of the window could not be set: {icon_error}"
            );
        }
    }
}

/// Uploads the atlas, the font pages and the logos as the layers of one texture array, in
/// place of the array there was.
///
/// Returns whether the array is created.
#[must_use]
pub(crate) fn try_create_atlases(
    atlases: &mut Option<AtlasArray>,
    gpu_device: &Gpu,
    atlas_surface: Option<&image::RgbaImage>,
    logos: &[Logo; LOGO_MAX],
    fonts: &[Font; FONT_COUNT],
) -> bool {
    let surfaces_of_the_layers: Option<Vec<image::DynamicImage>> = iter::once(atlas_surface)
        .chain(
            fonts
                .iter()
                .filter_map(|font| font.page.as_ref())
                .map(|font_page| font_page.surface.as_ref()),
        )
        .chain(logos.iter().map(|logo| logo.surface.as_ref()))
        .map(|surface| surface.cloned().map(image::DynamicImage::ImageRgba8))
        .collect();
    let Some(surfaces_of_the_layers) = surfaces_of_the_layers else {
        tracing::warn!("dimpact_chill_game | a layer of the atlas array has no picture");
        return false;
    };

    let Some(atlas_array) = create_atlas_array(
        gpu_device,
        &surfaces_of_the_layers,
        ATLAS_FORMAT,
        "dimpact_chill_game atlas array",
    ) else {
        return false;
    };

    *atlases = Some(atlas_array);

    true
}

/// Creates the GPU device of the window, which claims the window with its surface. The frame
/// textures always have the format of the frame, so the format stays.
///
/// Returns whether the GPU device is created.
#[must_use]
#[expect(
    clippy::needless_pass_by_ref_mut,
    reason = "same parameters as the Odin procedure, which sets the format of the frame from the window in a release build; the frame textures of the port always keep the format of the frame"
)]
pub(crate) fn try_create_gpu_device(
    frame_format: &mut wgpu::TextureFormat,
    window: &Arc<Window>,
    gpu_device: &mut Option<GpuOfGame<'_>>,
    surface: &mut Option<SurfaceOfWindow>,
) -> bool {
    let mut instance_descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    instance_descriptor.backends = GPU_BACKENDS;
    let instance = wgpu::Instance::new(instance_descriptor);
    let surface_of_the_window = match instance.create_surface(Arc::clone(window)) {
        Ok(surface_of_the_window) => surface_of_the_window,
        Err(surface_error) => {
            tracing::error!(
                "dimpact_chill_game | the GPU device could not claim the window: {surface_error}"
            );
            return false;
        }
    };

    let Some((gpu, adapter)) =
        Gpu::new_on_instance(&instance, Some(&surface_of_the_window), GAME_TITLE)
    else {
        tracing::error!("dimpact_chill_game | the GPU device could not be created");
        return false;
    };

    let capabilities = surface_of_the_window.get_capabilities(&adapter);

    const SURFACE_FORMATS_PREFERRED: [wgpu::TextureFormat; 2] = [
        wgpu::TextureFormat::Bgra8Unorm,
        wgpu::TextureFormat::Rgba8Unorm,
    ];
    let format = SURFACE_FORMATS_PREFERRED
        .into_iter()
        .find(|format| capabilities.formats.contains(format))
        .or_else(|| capabilities.formats.first().copied());
    let (Some(format), Some(&alpha_mode)) = (format, capabilities.alpha_modes.first()) else {
        tracing::error!(
            "dimpact_chill_game | the {} driver takes no surface format of the window",
            adapter.get_info().driver
        );
        return false;
    };

    let size = window.inner_size();

    const WINDOW_PRESENT_MODE: wgpu::PresentMode = wgpu::PresentMode::Fifo;
    let configuration = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        color_space: wgpu::SurfaceColorSpace::Auto,
        width: size.width,
        height: size.height,
        present_mode: WINDOW_PRESENT_MODE,
        desired_maximum_frame_latency: 2,
        alpha_mode,
        view_formats: Vec::new(),
    };
    if size.width > 0 && size.height > 0 {
        surface_of_the_window.configure(&gpu.device, &configuration);
    }

    let blitter = wgpu::util::TextureBlitterBuilder::new(&gpu.device, format)
        .sample_type(BLIT_FILTER)
        .build();
    *surface = Some(SurfaceOfWindow {
        surface: surface_of_the_window,
        configuration,
        blitter,
    });
    *gpu_device = Some(GpuOfGame::Owned(Box::new(gpu)));
    tracing::debug!(
        "dimpact_chill_game | the frame textures draw in {frame_format:?} and the window shows {format:?}"
    );

    true
}

/// Creates the pipelines of the world, the frames, the overlay and the interface, which all draw
/// in the format of the frame textures.
///
/// Returns whether every pipeline is created.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "same parameters as the Odin procedure, and the bindings wgpu needs"
)]
pub(crate) fn try_create_pipelines(
    world_pipeline: &mut Option<wgpu::RenderPipeline>,
    post_pipeline: &mut Option<wgpu::RenderPipeline>,
    overlay_pipeline: &mut Option<wgpu::RenderPipeline>,
    ui_pipeline: &mut Option<wgpu::RenderPipeline>,
    frame_format: wgpu::TextureFormat,
    gpu_device: &Gpu,
    asset_pack: &Pack,
    uniform_bind_group_layout: &wgpu::BindGroupLayout,
    bindings: &BindingsOfRenderer,
) -> bool {
    const SPRITE_VERTEX_INPUTS: SpriteVertexInputs =
        SpriteVertexInputs::from_locations(&[0, 1, 2, 3, 4, 5, 6]);
    let Some(pipeline_of_the_world) = create_quad_pipeline(
        gpu_device,
        "dimpact_chill_game pipeline world",
        "sprite_vertex",
        "sprite_fragment",
        SPRITE_VERTEX_INPUTS,
        frame_format,
        asset_pack,
        uniform_bind_group_layout,
        bindings,
    ) else {
        return false;
    };

    *world_pipeline = Some(pipeline_of_the_world);

    const SHAKE_VERTEX_INPUTS: SpriteVertexInputs =
        SpriteVertexInputs::from_locations(&[0, 1, 2, 3]);
    let Some(pipeline_of_the_post) = create_quad_pipeline(
        gpu_device,
        "dimpact_chill_game pipeline post",
        "shake_vertex",
        "frame_fragment",
        SHAKE_VERTEX_INPUTS,
        frame_format,
        asset_pack,
        uniform_bind_group_layout,
        bindings,
    ) else {
        return false;
    };

    *post_pipeline = Some(pipeline_of_the_post);

    let Some(pipeline_of_the_overlay) = create_quad_pipeline(
        gpu_device,
        "dimpact_chill_game pipeline overlay",
        "sprite_vertex",
        "sprite_fragment",
        SPRITE_VERTEX_INPUTS,
        frame_format,
        asset_pack,
        uniform_bind_group_layout,
        bindings,
    ) else {
        return false;
    };

    *overlay_pipeline = Some(pipeline_of_the_overlay);

    let Some(pipeline_of_the_ui) = create_quad_pipeline(
        gpu_device,
        "dimpact_chill_game pipeline ui",
        "sprite_vertex",
        "sprite_fragment",
        SPRITE_VERTEX_INPUTS,
        frame_format,
        asset_pack,
        uniform_bind_group_layout,
        bindings,
    ) else {
        return false;
    };

    *ui_pipeline = Some(pipeline_of_the_ui);

    true
}

/// Makes the frame texture and the final frame texture a size.
///
/// Returns whether the textures have the size. When they could not be made, the size is kept,
/// so they are not tried again before the size changes.
#[must_use]
pub(crate) fn try_fit_frame_textures_to_size(
    world_target: &mut Option<wgpu::Texture>,
    output_texture: &mut Option<wgpu::Texture>,
    frame_size: &mut IVec2,
    gpu_device: &Gpu,
    frame_format: wgpu::TextureFormat,
    size: IVec2,
) -> bool {
    let result = are_frame_textures_present(world_target.as_ref(), output_texture.as_ref());
    if *frame_size == size {
        return result;
    }

    *frame_size = size;
    let frame_textures = create_color_target_texture(
        gpu_device,
        frame_format,
        size,
        "dimpact_chill_game frame texture",
    )
    .and_then(|frame_texture| {
        create_color_target_texture(
            gpu_device,
            frame_format,
            size,
            "dimpact_chill_game output texture",
        )
        .map(|texture_of_the_output| (frame_texture, texture_of_the_output))
    });
    let Some((frame_texture, texture_of_the_output)) = frame_textures else {
        *world_target = None;
        *output_texture = None;
        return false;
    };

    *world_target = Some(frame_texture);
    *output_texture = Some(texture_of_the_output);
    tracing::debug!(
        "dimpact_chill_game | the frame textures are made again in {} by {} pixels",
        size.x,
        size.y
    );

    true
}

/// Loads the pictures of the atlas and the logos from the pack, and the sizes of the logos, and
/// sets the icon of the window, when there is one, from the atlas.
///
/// Returns whether every picture is loaded.
#[must_use]
pub(crate) fn try_load_surfaces_of_atlases_and_logos(
    window: Option<&Window>,
    atlas_surface: &mut Option<image::RgbaImage>,
    logos: &mut [Logo; LOGO_MAX],
    asset_pack: &Pack,
) -> bool {
    let pixel_format = determine_pixel_format_based_on_texture_format(ATLAS_FORMAT);
    let Some(surface_of_the_atlas) =
        load_surface_of_image_from_pack(ATLAS_FILE, pixel_format, asset_pack)
    else {
        return false;
    };

    if let Some(window) = window {
        set_icon_of_window(window, &surface_of_the_atlas);
    }

    *atlas_surface = Some(surface_of_the_atlas);

    const LOGO_FILES: [&str; LOGO_MAX] = ["graphics/dimpact_logo.svg"];
    for (logo, logo_file) in logos.iter_mut().zip(LOGO_FILES) {
        let Some(surface_of_the_logo) =
            load_surface_of_image_from_pack(logo_file, pixel_format, asset_pack)
        else {
            return false;
        };

        logo.size = IVec2::new(
            i32::try_from(surface_of_the_logo.width()).unwrap_or(0),
            i32::try_from(surface_of_the_logo.height()).unwrap_or(0),
        );
        logo.surface = Some(surface_of_the_logo);
    }

    true
}

/// Configures the surface of the window at a size, when it has another size.
pub(crate) fn configure_surface_of_window(
    gpu_device: &Gpu,
    surface_of_the_window: &mut SurfaceOfWindow,
    size: IVec2,
) {
    let (Ok(width), Ok(height)) = (u32::try_from(size.x), u32::try_from(size.y)) else {
        return;
    };
    if width == 0 || height == 0 {
        return;
    }

    let configuration = &mut surface_of_the_window.configuration;
    if configuration.width == width && configuration.height == height {
        return;
    }

    configuration.width = width;
    configuration.height = height;
    surface_of_the_window
        .surface
        .configure(&gpu_device.device, configuration);
}

/// Creates the bind group of a texture, as an array of layers, and the sampler.
#[must_use]
pub(crate) fn create_texture_bind_group(
    gpu_device: &Gpu,
    layout: &wgpu::BindGroupLayout,
    texture: &wgpu::Texture,
    sampler: &wgpu::Sampler,
    name: &str,
) -> wgpu::BindGroup {
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some(name),
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..wgpu::TextureViewDescriptor::default()
    });

    gpu_device
        .device
        .create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(name),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
}

/// Returns the texture of the surface of the window to draw the frame on.
///
/// Returns `None` when the surface has no size or no texture can be acquired; when the surface
/// is outdated or lost, it is configured again for the next frame.
#[must_use]
fn acquire_texture_of_surface(
    gpu_device: &Gpu,
    surface_of_the_window: &SurfaceOfWindow,
) -> Option<wgpu::SurfaceTexture> {
    let configuration = &surface_of_the_window.configuration;
    if configuration.width == 0 || configuration.height == 0 {
        return None;
    }

    match surface_of_the_window.surface.get_current_texture() {
        wgpu::CurrentSurfaceTexture::Success(surface_texture)
        | wgpu::CurrentSurfaceTexture::Suboptimal(surface_texture) => Some(surface_texture),
        wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
            surface_of_the_window
                .surface
                .configure(&gpu_device.device, configuration);
            None
        }
        wgpu::CurrentSurfaceTexture::Timeout
        | wgpu::CurrentSurfaceTexture::Occluded
        | wgpu::CurrentSurfaceTexture::Validation => None,
    }
}

/// Returns the wgpu color of a color.
#[must_use]
const fn convert_fcolor_to_wgpu_color(color: FColor) -> wgpu::Color {
    wgpu::Color {
        r: color.r as f64,
        g: color.g as f64,
        b: color.b as f64,
        a: color.a as f64,
    }
}

/// Returns a white surface of a glyph whose alpha is the coverage of its mask, or `None`
/// when the glyph has no width or height or the mask does not fill the surface.
#[must_use]
fn convert_mask_of_glyph_to_surface(
    mask: &[u8],
    width: u32,
    height: u32,
    pixel_format: PixelFormat,
) -> Option<image::RgbaImage> {
    if width == 0 || height == 0 {
        return None;
    }

    let pixels: Vec<u8> = mask
        .iter()
        .flat_map(|coverage| match pixel_format {
            PixelFormat::Rgba32 | PixelFormat::Bgra32 => [u8::MAX, u8::MAX, u8::MAX, *coverage],
        })
        .collect();

    image::RgbaImage::from_raw(width, height, pixels)
}

/// Creates the layouts of the uniform block and the texture array, and one uniform buffer and
/// bind group for each uniform slot: world, post, overlay and UI.
///
/// Returns the bindings of the renderer and the layout of the uniform block.
#[must_use]
fn create_bindings_of_renderer(gpu_device: &Gpu) -> (BindingsOfRenderer, wgpu::BindGroupLayout) {
    let device = &gpu_device.device;
    let uniform_bind_group_layout =
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dimpact_chill_game uniform block"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
    let texture_bind_group_layout =
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dimpact_chill_game texture array"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

    /// Every uniform slot, in the order of the enum.
    const UNIFORM_SLOT_KINDS: [UniformSlotKind; 4] = [
        UniformSlotKind::World,
        UniformSlotKind::Post,
        UniformSlotKind::Overlay,
        UniformSlotKind::Ui,
    ];
    let uniform_slots = UNIFORM_SLOT_KINDS
        .into_iter()
        .map(|kind| {
            const UNIFORM_BLOCK_SIZE_MAX: u64 = 80;
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("dimpact_chill_game uniform block"),
                size: UNIFORM_BLOCK_SIZE_MAX,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("dimpact_chill_game uniform block"),
                layout: &uniform_bind_group_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                }],
            });
            UniformSlot {
                kind,
                buffer,
                bind_group,
            }
        })
        .collect();

    let bindings = BindingsOfRenderer {
        texture_bind_group_layout,
        uniform_slots,
    };

    (bindings, uniform_bind_group_layout)
}

/// Opens the window and its GPU device, or takes the GPU of the tests, and creates the pipelines,
/// the sampler, the quad, the pictures of the layers, the font pages and the atlases.
///
/// Returns whether the graphics are set up.
#[must_use]
pub(crate) fn try_set_up_graphics<'gpu>(
    render_configuration: &mut RenderConfiguration<'gpu>,
    renderer: &mut Renderer,
    game_version: &str,
    asset_pack: &Pack,
    graphics_kind: GraphicsKind<'_, 'gpu>,
) -> bool {
    match graphics_kind {
        GraphicsKind::Window {
            event_loop,
            window_events,
        } => {
            let Some(window) = create_window(
                event_loop,
                window_events,
                render_configuration.screen_look.title,
                game_version,
            ) else {
                return false;
            };

            render_configuration.window = Some(Arc::clone(&window));
            if !try_create_gpu_device(
                &mut render_configuration.frame_format,
                &window,
                &mut render_configuration.gpu_device,
                &mut render_configuration.surface,
            ) {
                return false;
            }
        }
        GraphicsKind::Headless { gpu, window_size } => {
            render_configuration.gpu_device = Some(GpuOfGame::Shared(gpu));
            render_configuration.window_size_without_window = window_size;
        }
    }

    let Some(gpu_of_the_game) = &render_configuration.gpu_device else {
        return false;
    };
    let gpu_device = read_gpu_of_game(gpu_of_the_game);

    let (bindings, uniform_bind_group_layout) = create_bindings_of_renderer(gpu_device);
    if !try_create_pipelines(
        &mut renderer.world.render_pipeline,
        &mut renderer.post.render_pipeline,
        &mut renderer.overlay.render_pipeline,
        &mut renderer.ui.render_pipeline,
        render_configuration.frame_format,
        gpu_device,
        asset_pack,
        &uniform_bind_group_layout,
        &bindings,
    ) {
        return false;
    }
    renderer.bindings = Some(bindings);

    let Some(sampler) = create_sampler(gpu_device) else {
        return false;
    };
    renderer.sampler = Some(sampler);

    let Some(quad_geometry) = create_quad_geometry(gpu_device, "dimpact_chill_game quad") else {
        return false;
    };
    renderer.quad_geometry = Some(quad_geometry);

    if !try_load_surfaces_of_atlases_and_logos(
        render_configuration.window.as_deref(),
        &mut render_configuration.atlas_surface,
        &mut render_configuration.logos,
        asset_pack,
    ) {
        return false;
    }

    if !build_font_pages_at_set_up(
        render_configuration.projection_size,
        render_configuration.font_page_format,
        render_configuration.font_page_width,
        render_configuration.font_page_padding,
        render_configuration.font_page_leading,
        &mut render_configuration.fonts,
        render_configuration.window.as_deref(),
        render_configuration.window_size_without_window,
        asset_pack,
    ) {
        return false;
    }

    try_create_atlases(
        &mut renderer.atlases,
        gpu_device,
        render_configuration.atlas_surface.as_ref(),
        &render_configuration.logos,
        &render_configuration.fonts,
    )
}

//! The GPU device, sprite instances and the buffers and textures the games draw with.

use bytemuck::{Pod, Zeroable};
use glam::{IVec2, Vec2};

use crate::types::{FColor, FRect};

/// The format of the texture atlases.
pub const ATLAS_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// The filter used when a frame is scaled onto the screen.
pub const BLIT_FILTER: wgpu::FilterMode = wgpu::FilterMode::Nearest;
/// The largest value of a color channel in bytes.
pub const COLOR_COMPONENT_MAX: f32 = 255.0;
/// The first character the font atlases hold.
pub const FONT_GLYPH_FIRST: u32 = 32;
/// The last character the font atlases hold.
pub const FONT_GLYPH_LAST: u32 = 126;
/// How many characters the font atlases hold.
pub const FONT_GLYPH_COUNT: u32 = FONT_GLYPH_LAST - FONT_GLYPH_FIRST + 1;
/// The format of the frames the games draw into.
pub const FRAME_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// How many frame times the debug overlay keeps.
pub const FRAME_HISTORY_MAX: usize = 120;
/// The GPU backends the games use.
pub const GPU_BACKENDS: wgpu::Backends = wgpu::Backends::VULKAN;
/// The color that leaves a sprite as it is.
pub const NO_TINT_COLOR: FColor = FColor {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 1.0,
};
/// How many indices the two triangles of a quad take.
pub const QUAD_INDEX_COUNT: usize = 2 * 3;
/// The vertex buffer slot of the quad corners.
pub const QUAD_VERTEX_BUFFER_SLOT: u32 = 0;
/// How samplers treat coordinates outside a texture.
pub const SAMPLER_ADDRESS_MODE: wgpu::AddressMode = wgpu::AddressMode::ClampToEdge;
/// How samplers filter texels.
pub const SAMPLER_FILTER: wgpu::FilterMode = wgpu::FilterMode::Nearest;
/// How samplers filter between mip levels.
pub const SAMPLER_MIPMAP_MODE: wgpu::MipmapFilterMode = wgpu::MipmapFilterMode::Nearest;
/// The vertex buffer slot of the sprite instances.
pub const SPRITE_INSTANCE_BUFFER_SLOT: u32 = 1;
/// How many vertex attributes a sprite shader can read.
const SPRITE_VERTEX_ATTRIBUTE_COUNT: u32 = 7;
/// Whether the game windows can be resized.
pub const WINDOW_IS_RESIZABLE: bool = true;

/// The GPU the games and tests draw with.
#[derive(Debug)]
pub struct Gpu {
    /// The device the resources live on.
    pub device: wgpu::Device,
    /// The queue the commands are submitted to.
    pub queue: wgpu::Queue,
}

impl Gpu {
    /// Starts a GPU without a window, as the tests and the offscreen renders use it.
    ///
    /// Returns `None` when no Vulkan adapter or device can be started.
    #[must_use]
    pub(crate) fn new_headless(name: &str) -> Option<Self> {
        let mut instance_descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        instance_descriptor.backends = GPU_BACKENDS;
        let instance = wgpu::Instance::new(instance_descriptor);
        let (result, _adapter) = Self::new_on_instance(&instance, None, name)?;

        Some(result)
    }

    /// Starts a GPU on an instance, compatible with the surface when one is given, and hands back
    /// the adapter it runs on next to it, for the set-up that reads the adapter once, such as the
    /// capabilities of the surface.
    ///
    /// The instance is only needed while the GPU starts: the device and the surface keep alive
    /// what they need of it.
    ///
    /// Returns `None` when no adapter or device can be started.
    #[must_use]
    pub fn new_on_instance(
        instance: &wgpu::Instance,
        compatible_surface: Option<&wgpu::Surface<'_>>,
        name: &str,
    ) -> Option<(Self, wgpu::Adapter)> {
        let adapter_options = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface,
            apply_limit_buckets: false,
        };
        let adapter =
            match futures_lite::future::block_on(instance.request_adapter(&adapter_options)) {
                Ok(adapter) => adapter,
                Err(error) => {
                    tracing::error!("utils | no GPU adapter was found for the {name}: {error}");
                    return None;
                }
            };

        let device_descriptor = wgpu::DeviceDescriptor {
            label: Some(name),
            ..wgpu::DeviceDescriptor::default()
        };
        let (device, queue) =
            match futures_lite::future::block_on(adapter.request_device(&device_descriptor)) {
                Ok(device_and_queue) => device_and_queue,
                Err(error) => {
                    tracing::error!(
                        "utils | the GPU device of the {name} could not be created: {error}"
                    );
                    return None;
                }
            };

        Some((Self { device, queue }, adapter))
    }

    /// Waits until the GPU has finished every submitted command.
    pub(crate) fn wait_until_idle(&self) {
        if let Err(error) = self.device.poll(wgpu::PollType::wait_indefinitely()) {
            tracing::warn!("utils | waiting for the GPU failed: {error}");
        }
    }
}

/// Where the bytes of an upload go.
#[derive(Clone, Copy, Debug)]
pub enum GpuUploadRegion<'a> {
    /// A range of a buffer.
    Buffer {
        /// The buffer.
        buffer: &'a wgpu::Buffer,
        /// The offset in the buffer.
        offset: u64,
        /// The size of the range.
        size: u64,
    },
    /// A rectangle of a texture.
    Texture {
        /// The texture.
        texture: &'a wgpu::Texture,
        /// The array layer of the texture.
        layer: u32,
        /// The left edge of the rectangle.
        x: u32,
        /// The top edge of the rectangle.
        y: u32,
        /// The width of the rectangle.
        w: u32,
        /// The height of the rectangle.
        h: u32,
    },
}

/// One upload: where its bytes start in the source and where they go.
#[derive(Clone, Copy, Debug)]
pub struct GpuUpload<'a> {
    /// The offset of the bytes in the source.
    offset: u32,
    /// Where the bytes go.
    region: GpuUploadRegion<'a>,
}

impl<'a> GpuUpload<'a> {
    /// Creates an upload.
    #[must_use]
    pub const fn new(offset: u32, region: GpuUploadRegion<'a>) -> Self {
        Self { offset, region }
    }
}

/// A GPU buffer of instances that grows when a longer list is uploaded.
#[derive(Debug)]
pub struct InstanceBuffer {
    /// The GPU buffer, or `None` before the first upload.
    pub buffer: Option<wgpu::Buffer>,
    /// The size of the GPU buffer in bytes.
    capacity: u32,
    /// How the GPU buffer is used.
    usage: wgpu::BufferUsages,
    /// The debug name of the GPU buffer.
    name: String,
}

/// Creates an instance buffer without a GPU buffer yet.
#[must_use]
pub fn create_instance_buffer(usage: wgpu::BufferUsages, name: &str) -> InstanceBuffer {
    InstanceBuffer {
        buffer: None,
        capacity: 0,
        usage,
        name: name.to_owned(),
    }
}

/// One sprite as the sprite shaders read it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct SpriteInstance {
    /// The top left corner on the screen.
    pub pos: Vec2,
    /// The size on the screen.
    pub size: Vec2,
    /// The texture rectangle as left, top, right and bottom between 0 and 1.
    pub uv_rect: [f32; 4],
    /// The tint color.
    pub(crate) color: FColor,
    /// The rotation in radians.
    pub rotation: f32,
    /// The atlas layer the sprite is read from.
    pub atlas_index: u32,
    /// Padding to a multiple of 16 bytes.
    pub(crate) padding: [f32; 2],
}

/// Creates the sprite instance of a rectangle of an atlas page drawn at a destination.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "atlas layers stay far below the size where f32 loses whole texels"
)]
pub fn create_sprite_instance_from_page(
    location_page: FRect,
    layer_size: IVec2,
    destination: FRect,
    rotation: f32,
    color: FColor,
    atlas_index: u32,
) -> SpriteInstance {
    let uv_rect = if layer_size.x > 0 && layer_size.y > 0 {
        let layer_width = layer_size.x as f32;
        let layer_height = layer_size.y as f32;
        [
            location_page.x / layer_width,
            location_page.y / layer_height,
            (location_page.x + location_page.w) / layer_width,
            (location_page.y + location_page.h) / layer_height,
        ]
    } else {
        [0.0, 0.0, 0.0, 0.0]
    };

    SpriteInstance {
        pos: Vec2::new(destination.x, destination.y),
        size: Vec2::new(destination.w, destination.h),
        uv_rect,
        color,
        rotation,
        atlas_index,
        padding: [0.0, 0.0],
    }
}

/// The vertex locations a sprite shader reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpriteVertexInputs {
    /// The locations as bits: bit `n` is set when the shader reads location `n`.
    locations: u32,
}

impl SpriteVertexInputs {
    /// Creates the set of the given vertex locations.
    #[must_use]
    pub const fn from_locations(locations: &[u32]) -> Self {
        let mut bits = 0;
        let mut remaining = locations;
        while let [location, rest @ ..] = remaining {
            if *location < SPRITE_VERTEX_ATTRIBUTE_COUNT {
                bits |= 1 << *location;
            }
            remaining = rest;
        }

        Self { locations: bits }
    }

    /// Returns whether the set holds a vertex location.
    #[must_use]
    pub(crate) const fn contains(self, location: u32) -> bool {
        location < SPRITE_VERTEX_ATTRIBUTE_COUNT && self.locations & (1 << location) != 0
    }
}

/// How one vertex buffer slot steps through its buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpriteVertexBufferDescription {
    /// The bytes from one element to the next.
    pub pitch: u64,
    /// Whether the slot steps per vertex or per instance.
    pub input_rate: wgpu::VertexStepMode,
}

/// One vertex attribute a sprite shader reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SpriteVertexAttribute {
    /// The shader location.
    pub(crate) location: u32,
    /// The vertex buffer slot the attribute is read from.
    pub(crate) buffer_slot: u32,
    /// The format of the attribute.
    pub(crate) format: wgpu::VertexFormat,
    /// The offset of the attribute in its element.
    pub(crate) offset: u64,
}

/// The vertex buffers and the attributes of a sprite shader.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpriteVertexLayout {
    /// The quad slot and the instance slot.
    pub buffer_descriptions: [SpriteVertexBufferDescription; 2],
    /// The attributes the shader reads, in the order of their locations.
    pub(crate) attributes: Vec<SpriteVertexAttribute>,
}

impl SpriteVertexLayout {
    /// Returns the wgpu attributes of one vertex buffer slot.
    #[must_use]
    pub fn wgpu_attributes_of_slot(&self, slot: u32) -> Vec<wgpu::VertexAttribute> {
        self.attributes
            .iter()
            .filter(|attribute| attribute.buffer_slot == slot)
            .map(|attribute| wgpu::VertexAttribute {
                format: attribute.format,
                offset: attribute.offset,
                shader_location: attribute.location,
            })
            .collect()
    }
}

/// Creates the vertex layout of a sprite shader that reads the given locations.
#[must_use]
pub fn create_sprite_vertex_layout(vertex_inputs: SpriteVertexInputs) -> SpriteVertexLayout {
    let attributes_of_every_location = [
        SpriteVertexAttribute {
            location: 0,
            buffer_slot: QUAD_VERTEX_BUFFER_SLOT,
            format: wgpu::VertexFormat::Float32x2,
            offset: 0,
        },
        SpriteVertexAttribute {
            location: 1,
            buffer_slot: SPRITE_INSTANCE_BUFFER_SLOT,
            format: wgpu::VertexFormat::Float32x2,
            offset: std::mem::offset_of!(SpriteInstance, pos) as u64,
        },
        SpriteVertexAttribute {
            location: 2,
            buffer_slot: SPRITE_INSTANCE_BUFFER_SLOT,
            format: wgpu::VertexFormat::Float32x2,
            offset: std::mem::offset_of!(SpriteInstance, size) as u64,
        },
        SpriteVertexAttribute {
            location: 3,
            buffer_slot: SPRITE_INSTANCE_BUFFER_SLOT,
            format: wgpu::VertexFormat::Float32x4,
            offset: std::mem::offset_of!(SpriteInstance, uv_rect) as u64,
        },
        SpriteVertexAttribute {
            location: 4,
            buffer_slot: SPRITE_INSTANCE_BUFFER_SLOT,
            format: wgpu::VertexFormat::Float32x4,
            offset: std::mem::offset_of!(SpriteInstance, color) as u64,
        },
        SpriteVertexAttribute {
            location: 5,
            buffer_slot: SPRITE_INSTANCE_BUFFER_SLOT,
            format: wgpu::VertexFormat::Float32,
            offset: std::mem::offset_of!(SpriteInstance, rotation) as u64,
        },
        SpriteVertexAttribute {
            location: 6,
            buffer_slot: SPRITE_INSTANCE_BUFFER_SLOT,
            format: wgpu::VertexFormat::Uint32,
            offset: std::mem::offset_of!(SpriteInstance, atlas_index) as u64,
        },
    ];

    SpriteVertexLayout {
        buffer_descriptions: [
            SpriteVertexBufferDescription {
                pitch: size_of::<Vec2>() as u64,
                input_rate: wgpu::VertexStepMode::Vertex,
            },
            SpriteVertexBufferDescription {
                pitch: size_of::<SpriteInstance>() as u64,
                input_rate: wgpu::VertexStepMode::Instance,
            },
        ],
        attributes: attributes_of_every_location
            .into_iter()
            .filter(|attribute| vertex_inputs.contains(attribute.location))
            .collect(),
    }
}

/// The unit quad on the GPU.
#[derive(Debug)]
pub struct QuadGeometry {
    /// The corners of the quad.
    pub(crate) vertex_buffer: wgpu::Buffer,
    /// The indices of the two triangles of the quad.
    pub(crate) index_buffer: wgpu::Buffer,
}

/// Creates the unit quad on the GPU and uploads its corners and indices.
///
/// Returns `None` when the buffers could not be created or filled.
#[must_use]
pub fn create_quad_geometry(gpu: &Gpu, name: &str) -> Option<QuadGeometry> {
    const QUAD_CORNER_COUNT: usize = 4;
    const QUAD_CORNERS: [Vec2; QUAD_CORNER_COUNT] = [
        Vec2::new(0.0, 0.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(0.0, 1.0),
        Vec2::new(1.0, 1.0),
    ];
    let corner_bytes: &[u8] = bytemuck::cast_slice(&QUAD_CORNERS);

    const QUAD_INDICES: [u16; QUAD_INDEX_COUNT] = [2, 3, 0, 0, 3, 1];
    let index_bytes: &[u8] = bytemuck::cast_slice(&QUAD_INDICES);
    let size_corners = u64::try_from(corner_bytes.len()).ok()?;
    let size_indices = u64::try_from(index_bytes.len()).ok()?;

    let label = create_properties_with_debug_name(name);
    let vertex_buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: label.as_deref(),
        size: size_corners,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let index_buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: label.as_deref(),
        size: size_indices,
        usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let bytes = [corner_bytes, index_bytes].concat();
    let uploads = [
        GpuUpload::new(
            0,
            GpuUploadRegion::Buffer {
                buffer: &vertex_buffer,
                offset: 0,
                size: size_corners,
            },
        ),
        GpuUpload::new(
            u32::try_from(size_corners).ok()?,
            GpuUploadRegion::Buffer {
                buffer: &index_buffer,
                offset: 0,
                size: size_indices,
            },
        ),
    ];
    if !try_upload_bytes_to_gpu_once(gpu, &bytes, &uploads, name) {
        return None;
    }

    Some(QuadGeometry {
        vertex_buffer,
        index_buffer,
    })
}

/// Binds the quad corners, the quad indices and the sprite instances to a render pass.
pub fn bind_quad_and_instances(
    render_pass: &mut wgpu::RenderPass<'_>,
    quad_geometry: &QuadGeometry,
    instance_buffer: &wgpu::Buffer,
) {
    render_pass.set_vertex_buffer(
        QUAD_VERTEX_BUFFER_SLOT,
        quad_geometry.vertex_buffer.slice(..),
    );
    render_pass.set_vertex_buffer(SPRITE_INSTANCE_BUFFER_SLOT, instance_buffer.slice(..));
    render_pass.set_index_buffer(
        quad_geometry.index_buffer.slice(..),
        wgpu::IndexFormat::Uint16,
    );
}

/// Returns the capacity an instance buffer grows to: twice its capacity, or the size it needs
/// when that is larger.
#[must_use]
pub(crate) fn calculate_grown_capacity(capacity: u32, size_needed: u32) -> u32 {
    size_needed.max(capacity.saturating_mul(2))
}

/// Creates a texture to draw into that shaders can read and the tests can copy back.
///
/// Returns `None` when the size is not positive or the texture could not be created.
#[must_use]
pub fn create_color_target_texture(
    gpu: &Gpu,
    format: wgpu::TextureFormat,
    size: IVec2,
    name: &str,
) -> Option<wgpu::Texture> {
    let width = u32::try_from(size.x).ok().filter(|&width| width > 0)?;
    let height = u32::try_from(size.y).ok().filter(|&height| height > 0)?;
    let label = create_properties_with_debug_name(name);

    let error_scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let result = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: label.as_deref(),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    if let Some(error) = futures_lite::future::block_on(error_scope.pop()) {
        tracing::warn!("utils | the color target {name} could not be created: {error}");
        return None;
    }

    Some(result)
}

/// Creates the debug label the GPU resources of a name carry.
///
/// Returns `None` for an empty name.
#[must_use]
pub fn create_properties_with_debug_name(name: &str) -> Option<String> {
    if name.is_empty() {
        return None;
    }

    Some(name.to_owned())
}

/// Makes the GPU buffer of an instance buffer at least the size it needs.
///
/// Returns whether the buffer has the size it needs.
#[must_use]
pub(crate) fn try_fit_instance_buffer_to_size(
    gpu: &Gpu,
    instance_buffer: &mut InstanceBuffer,
    size_needed: u32,
) -> bool {
    if size_needed <= instance_buffer.capacity {
        return true;
    }

    let capacity = calculate_grown_capacity(instance_buffer.capacity, size_needed);
    let label = create_properties_with_debug_name(&instance_buffer.name);
    let error_scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: label.as_deref(),
        size: u64::from(capacity),
        usage: instance_buffer.usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    if let Some(error) = futures_lite::future::block_on(error_scope.pop()) {
        tracing::warn!(
            "utils | the GPU buffer of the {} could not be created: {error}",
            instance_buffer.name
        );
        return false;
    }

    instance_buffer.buffer = Some(buffer);
    instance_buffer.capacity = capacity;
    true
}

/// Uploads bytes to GPU buffers and textures and submits the upload.
///
/// Returns whether every upload was accepted by the GPU.
#[must_use]
pub fn try_upload_bytes_to_gpu_once(
    gpu: &Gpu,
    bytes: &[u8],
    uploads: &[GpuUpload<'_>],
    name: &str,
) -> bool {
    let error_scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    for upload in uploads {
        let Ok(start) = usize::try_from(upload.offset) else {
            tracing::warn!("utils | the upload of the {name} starts past the end of its bytes");
            return false;
        };

        match upload.region {
            GpuUploadRegion::Buffer {
                buffer,
                offset,
                size,
            } => {
                let Some(data) = usize::try_from(size)
                    .ok()
                    .and_then(|size| bytes.get(start..start.checked_add(size)?))
                else {
                    tracing::warn!(
                        "utils | the upload of the {name} reaches past the end of its bytes"
                    );
                    return false;
                };

                gpu.queue.write_buffer(buffer, offset, data);
            }
            GpuUploadRegion::Texture {
                texture,
                layer,
                x,
                y,
                w,
                h,
            } => {
                let Some(texel_size) = texture.format().block_copy_size(None) else {
                    tracing::warn!(
                        "utils | the texture of the upload of the {name} has no texel size"
                    );
                    return false;
                };
                let Some(data) = bytes.get(start..) else {
                    tracing::warn!(
                        "utils | the upload of the {name} starts past the end of its bytes"
                    );
                    return false;
                };

                gpu.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d { x, y, z: layer },
                        aspect: wgpu::TextureAspect::All,
                    },
                    data,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(w * texel_size),
                        rows_per_image: Some(h),
                    },
                    wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                );
            }
        }
    }

    let _submission = gpu.queue.submit([]);
    if let Some(error) = futures_lite::future::block_on(error_scope.pop()) {
        tracing::warn!("utils | the upload of the {name} was not accepted by the GPU: {error}");
        return false;
    }

    true
}

/// Uploads instances to an instance buffer, growing it when the list does not fit.
///
/// Returns whether the instances were uploaded.
#[must_use]
pub fn upload_to_instance_buffer(
    gpu: &Gpu,
    instance_buffer: &mut InstanceBuffer,
    bytes_instances: &[u8],
) -> bool {
    let Ok(size_instances) = u32::try_from(bytes_instances.len()) else {
        return false;
    };
    if size_instances == 0 {
        return true;
    }

    if !try_fit_instance_buffer_to_size(gpu, instance_buffer, size_instances) {
        return false;
    }

    let Some(buffer) = &instance_buffer.buffer else {
        return false;
    };
    gpu.queue.write_buffer(buffer, 0, bytes_instances);
    true
}

#[cfg(test)]
#[path = "graphics_tests.rs"]
mod tests;

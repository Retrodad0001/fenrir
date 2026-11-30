use glam::{IVec2, Vec2};

use super::{
    Gpu, GpuUpload, GpuUploadRegion, NO_TINT_COLOR, SPRITE_INSTANCE_BUFFER_SLOT, SpriteInstance,
    SpriteVertexAttribute, SpriteVertexInputs, calculate_grown_capacity,
    create_color_target_texture, create_instance_buffer, create_properties_with_debug_name,
    create_quad_geometry, create_sprite_instance_from_page, create_sprite_vertex_layout,
    try_upload_bytes_to_gpu_once, upload_to_instance_buffer,
};
use crate::test_helpers::create_gpu_of_the_test;
use crate::types::{FColor, FRect};

#[must_use]
fn start_gpu_device_of_test() -> Option<Gpu> {
    let result = create_gpu_of_the_test();
    assert!(
        result.is_some(),
        "the GPU device of the test should be created"
    );
    result
}

#[test]
fn render_given_gpu_buffer_when_bytes_are_uploaded_once_then_upload_succeeds() {
    let gpu_of_the_test = start_gpu_device_of_test();
    let Some(gpu) = gpu_of_the_test.as_ref() else {
        return;
    };

    const CURRENT_BYTE_COUNT: usize = 16;
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: CURRENT_BYTE_COUNT as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let current_bytes = [0_u8; CURRENT_BYTE_COUNT];
    let uploads = [GpuUpload::new(
        0,
        GpuUploadRegion::Buffer {
            buffer: &buffer,
            offset: 0,
            size: CURRENT_BYTE_COUNT as u64,
        },
    )];
    let uploaded = try_upload_bytes_to_gpu_once(gpu, &current_bytes, &uploads, "utils test upload");
    gpu.wait_until_idle();

    const EXPECTED_UPLOADED: bool = true;
    assert_eq!(
        uploaded, EXPECTED_UPLOADED,
        "that the bytes are uploaded to the GPU buffer should be {EXPECTED_UPLOADED}, it is {uploaded}"
    );
}

#[test]
fn render_given_gpu_when_color_target_texture_is_created_then_texture_exists() {
    let gpu_of_the_test = start_gpu_device_of_test();
    let Some(gpu) = gpu_of_the_test.as_ref() else {
        return;
    };
    let texture = create_color_target_texture(
        gpu,
        wgpu::TextureFormat::Rgba8Unorm,
        IVec2::new(16, 9),
        "utils test color target",
    );
    let texture_created = texture.is_some();

    const EXPECTED_TEXTURE_CREATED: bool = true;
    assert_eq!(
        texture_created, EXPECTED_TEXTURE_CREATED,
        "that the color target is created should be {EXPECTED_TEXTURE_CREATED}, it is {texture_created}"
    );
}

#[test]
fn given_list_larger_than_twice_capacity_when_instance_buffer_grows_then_capacity_is_size_of_list()
{
    const CURRENT_CAPACITY: u32 = 0;
    const CURRENT_SIZE_NEEDED: u32 = 192;
    let capacity_grown = calculate_grown_capacity(CURRENT_CAPACITY, CURRENT_SIZE_NEEDED);

    const EXPECTED_CAPACITY_GROWN: u32 = 192;
    assert_eq!(
        capacity_grown, EXPECTED_CAPACITY_GROWN,
        "the capacity of an empty instance buffer that needs {CURRENT_SIZE_NEEDED} bytes should grow to {EXPECTED_CAPACITY_GROWN}, it grows to {capacity_grown}"
    );
}

#[test]
fn given_list_within_twice_capacity_when_instance_buffer_grows_then_capacity_is_twice_capacity() {
    const CURRENT_CAPACITY: u32 = 640;
    const CURRENT_SIZE_NEEDED: u32 = 704;
    let capacity_grown = calculate_grown_capacity(CURRENT_CAPACITY, CURRENT_SIZE_NEEDED);

    const EXPECTED_CAPACITY_GROWN: u32 = 1280;
    assert_eq!(
        capacity_grown, EXPECTED_CAPACITY_GROWN,
        "the capacity of an instance buffer of {CURRENT_CAPACITY} bytes that needs {CURRENT_SIZE_NEEDED} should grow to {EXPECTED_CAPACITY_GROWN}, it grows to {capacity_grown}"
    );
}

#[test]
fn given_debug_name_when_properties_are_created_then_properties_exist() {
    let properties_created = create_properties_with_debug_name("utils test name").is_some();

    const EXPECTED_PROPERTIES_CREATED: bool = true;
    assert_eq!(
        properties_created, EXPECTED_PROPERTIES_CREATED,
        "that the properties with the debug name are created should be {EXPECTED_PROPERTIES_CREATED}, it is {properties_created}"
    );
}

#[test]
fn render_given_gpu_when_quad_geometry_is_created_then_quad_is_on_gpu() {
    let gpu_of_the_test = start_gpu_device_of_test();
    let Some(gpu) = gpu_of_the_test.as_ref() else {
        return;
    };
    let quad_geometry = create_quad_geometry(gpu, "utils test quad");
    let quad_on_gpu = quad_geometry.is_some();

    const EXPECTED_QUAD_ON_GPU: bool = true;
    assert_eq!(
        quad_on_gpu, EXPECTED_QUAD_ON_GPU,
        "that the corners and the indices of the quad are on the GPU should be {EXPECTED_QUAD_ON_GPU}, it is {quad_on_gpu}"
    );
}

#[test]
fn given_page_in_layer_when_sprite_instance_is_made_then_it_holds_texture_rect_of_page_in_layer() {
    const CURRENT_ATLAS_INDEX: u32 = 1;
    const CURRENT_DESTINATION: FRect = FRect {
        x: 10.0,
        y: 20.0,
        w: 30.0,
        h: 40.0,
    };
    const CURRENT_LAYER_SIZE: IVec2 = IVec2::new(128, 64);
    const CURRENT_LOCATION_PAGE: FRect = FRect {
        x: 64.0,
        y: 32.0,
        w: 16.0,
        h: 8.0,
    };
    let sprite_instance = create_sprite_instance_from_page(
        CURRENT_LOCATION_PAGE,
        CURRENT_LAYER_SIZE,
        CURRENT_DESTINATION,
        0.0,
        NO_TINT_COLOR,
        CURRENT_ATLAS_INDEX,
    );

    const EXPECTED_SPRITE_INSTANCE: SpriteInstance = SpriteInstance {
        pos: Vec2::new(10.0, 20.0),
        size: Vec2::new(30.0, 40.0),
        uv_rect: [0.5, 0.5, 0.625, 0.625],
        color: FColor {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        },
        rotation: 0.0,
        atlas_index: 1,
        padding: [0.0, 0.0],
    };
    assert_eq!(
        sprite_instance, EXPECTED_SPRITE_INSTANCE,
        "the sprite instance of the rect of the layer should be {EXPECTED_SPRITE_INSTANCE:?}, it is {sprite_instance:?}"
    );
}

#[test]
fn given_layer_without_size_when_sprite_instance_is_made_then_texture_rect_has_no_size() {
    const CURRENT_LAYER_SIZE: IVec2 = IVec2::new(0, 0);
    let sprite_instance = create_sprite_instance_from_page(
        FRect::new(64.0, 32.0, 16.0, 8.0),
        CURRENT_LAYER_SIZE,
        FRect::new(10.0, 20.0, 30.0, 40.0),
        0.0,
        NO_TINT_COLOR,
        0,
    );

    const EXPECTED_UV_RECT: [f32; 4] = [0.0, 0.0, 0.0, 0.0];
    assert_eq!(
        sprite_instance.uv_rect, EXPECTED_UV_RECT,
        "the texture rect of a layer without a size should be {EXPECTED_UV_RECT:?}, it is {:?}",
        sprite_instance.uv_rect
    );
}

#[test]
fn given_shader_reading_two_locations_when_sprite_vertex_layout_is_made_then_it_holds_only_those_locations()
 {
    const CURRENT_VERTEX_INPUTS: SpriteVertexInputs = SpriteVertexInputs::from_locations(&[0, 6]);
    let sprite_vertex_layout = create_sprite_vertex_layout(CURRENT_VERTEX_INPUTS);
    let attributes = sprite_vertex_layout.attributes;

    const EXPECTED_ATTRIBUTES: [SpriteVertexAttribute; 2] = [
        SpriteVertexAttribute {
            location: 0,
            buffer_slot: 0,
            format: wgpu::VertexFormat::Float32x2,
            offset: 0,
        },
        SpriteVertexAttribute {
            location: 6,
            buffer_slot: 1,
            format: wgpu::VertexFormat::Uint32,
            offset: 52,
        },
    ];
    assert_eq!(
        attributes, EXPECTED_ATTRIBUTES,
        "the attributes of a sprite vertex shader that reads the corner and the atlas index should be {EXPECTED_ATTRIBUTES:?}, they are {attributes:?}"
    );
}

#[test]
fn given_shader_reading_every_location_when_sprite_vertex_layout_is_made_then_instance_slot_steps_one_sprite_instance()
 {
    let sprite_vertex_layout =
        create_sprite_vertex_layout(SpriteVertexInputs::from_locations(&[0, 1, 2, 3, 4, 5, 6]));
    let description_instances = usize::try_from(SPRITE_INSTANCE_BUFFER_SLOT)
        .ok()
        .and_then(|slot| sprite_vertex_layout.buffer_descriptions.get(slot))
        .copied();
    assert!(
        description_instances.is_some(),
        "the sprite vertex layout should describe the instance slot"
    );
    let description_instances =
        description_instances.unwrap_or(sprite_vertex_layout.buffer_descriptions[0]);

    const EXPECTED_INPUT_RATE: wgpu::VertexStepMode = wgpu::VertexStepMode::Instance;
    const EXPECTED_PITCH: u64 = 64;
    assert!(
        description_instances.pitch == EXPECTED_PITCH
            && description_instances.input_rate == EXPECTED_INPUT_RATE,
        "the instance slot should step {EXPECTED_PITCH} bytes per {EXPECTED_INPUT_RATE:?}, it steps {} bytes per {:?}",
        description_instances.pitch,
        description_instances.input_rate
    );
}

#[test]
fn render_given_empty_instance_buffer_when_three_sprite_instances_are_uploaded_then_buffer_holds_them_on_gpu()
 {
    let gpu_of_the_test = start_gpu_device_of_test();
    let Some(gpu) = gpu_of_the_test.as_ref() else {
        return;
    };
    let mut instance_buffer =
        create_instance_buffer(wgpu::BufferUsages::VERTEX, "utils test instances");

    const CURRENT_INSTANCES: [SpriteInstance; 3] = [SpriteInstance {
        pos: Vec2::ZERO,
        size: Vec2::ZERO,
        uv_rect: [0.0; 4],
        color: FColor {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        },
        rotation: 0.0,
        atlas_index: 0,
        padding: [0.0; 2],
    }; 3];
    let uploaded = upload_to_instance_buffer(
        gpu,
        &mut instance_buffer,
        bytemuck::cast_slice(&CURRENT_INSTANCES),
    );
    let _submission = gpu.queue.submit([]);
    gpu.wait_until_idle();
    let buffer_on_gpu = instance_buffer.buffer.is_some();
    let capacity = instance_buffer.capacity;

    const EXPECTED_CAPACITY: u32 = 3 * 64;
    assert!(
        uploaded && buffer_on_gpu && capacity == EXPECTED_CAPACITY,
        "the upload of three sprite instances should leave a GPU buffer of {EXPECTED_CAPACITY} bytes, it uploaded {uploaded} into {capacity} bytes"
    );
}

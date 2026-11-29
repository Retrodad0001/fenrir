@group(1) @binding(0) var frame_texture: texture_2d_array<f32>;
@group(1) @binding(1) var frame_sampler: sampler;

const FRAME_LAYER: u32 = 0u;

struct PsInput {
    @location(0) uv: vec2<f32>,
}

@fragment
fn main(input: PsInput) -> @location(0) vec4<f32> {
    return textureSample(frame_texture, frame_sampler, input.uv, FRAME_LAYER);
}

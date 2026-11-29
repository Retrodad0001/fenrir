@group(1) @binding(0) var atlases: texture_2d_array<f32>;
@group(1) @binding(1) var atlas_sampler: sampler;

struct PsInput {
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) @interpolate(flat) atlas_index: u32,
}

@fragment
fn main(input: PsInput) -> @location(0) vec4<f32> {
    let sampled = textureSample(atlases, atlas_sampler, input.uv, input.atlas_index) * input.color;

    return sampled;
}

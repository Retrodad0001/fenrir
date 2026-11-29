@group(1) @binding(0) var atlases: texture_2d_array<f32>;
@group(1) @binding(1) var atlas_sampler: sampler;

const BLOOM_STRENGTH: f32 = 0.6;

struct PsInput {
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) bloom_strength: f32,
    @location(3) @interpolate(flat) atlas_index: u32,
}

@fragment
fn main(input: PsInput) -> @location(0) vec4<f32> {
    var sampled = textureSample(atlases, atlas_sampler, input.uv, input.atlas_index) * input.color;

    sampled = vec4<f32>(
        mix(sampled.rgb, vec3<f32>(1.0, 1.0, 1.0), input.bloom_strength * BLOOM_STRENGTH),
        sampled.a,
    );

    return sampled;
}

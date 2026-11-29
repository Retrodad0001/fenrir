@group(1) @binding(0) var frame_texture: texture_2d_array<f32>;
@group(1) @binding(1) var frame_sampler: sampler;
@group(1) @binding(2) var light_texture: texture_2d_array<f32>;
@group(1) @binding(3) var light_sampler: sampler;

struct AmbientUniform {
    ambient_light: f32,
}

@group(2) @binding(0) var<uniform> ambient_uniform: AmbientUniform;

const FRAME_LAYER: u32 = 0u;

struct PsInput {
    @location(0) uv: vec2<f32>,
}

@fragment
fn main(input: PsInput) -> @location(0) vec4<f32> {
    let floor_color = textureSample(frame_texture, frame_sampler, input.uv, FRAME_LAYER).rgb;
    let light_color = textureSample(light_texture, light_sampler, input.uv, FRAME_LAYER).rgb;

    return vec4<f32>(floor_color * (ambient_uniform.ambient_light + light_color), 1.0);
}

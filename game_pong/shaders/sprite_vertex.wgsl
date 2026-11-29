struct Ubo {
    mvp: mat4x4<f32>,
}

@group(0) @binding(0) var<uniform> ubo: Ubo;

struct VsInput {
    @location(0) unit_pos: vec2<f32>,
    @location(1) pos: vec2<f32>,
    @location(2) size: vec2<f32>,
    @location(3) uv_rect: vec4<f32>,
    @location(4) color: vec4<f32>,
    @location(6) atlas_index: u32,
}

struct VsOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) @interpolate(flat) atlas_index: u32,
}

@vertex
fn main(input: VsInput) -> VsOutput {
    var output: VsOutput;

    let pos = input.pos + input.size * input.unit_pos;

    output.position = ubo.mvp * vec4<f32>(pos, 0.0, 1.0);
    output.color = input.color;
    output.uv = mix(input.uv_rect.xy, input.uv_rect.zw, input.unit_pos);
    output.atlas_index = input.atlas_index;

    return output;
}

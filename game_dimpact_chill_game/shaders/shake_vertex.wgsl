struct Ubo {
    mvp: mat4x4<f32>,
    time: f32,
    shake: f32,
}

@group(0) @binding(0) var<uniform> ubo: Ubo;

struct VsInput {
    @location(0) unit_pos: vec2<f32>,
    @location(1) pos: vec2<f32>,
    @location(2) size: vec2<f32>,
    @location(3) uv_rect: vec4<f32>,
}

struct VsOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn main(input: VsInput) -> VsOutput {
    var output: VsOutput;

    let screen = input.pos + input.size * input.unit_pos;
    let wobble = vec2<f32>(sin(ubo.time * 57.0), cos(ubo.time * 43.0)) * ubo.shake * 0.03;

    output.position = ubo.mvp * vec4<f32>(screen.x * 2.0 - 1.0 + wobble.x, 1.0 - screen.y * 2.0 + wobble.y, 0.0, 1.0);
    output.uv = mix(input.uv_rect.xy, input.uv_rect.zw, input.unit_pos);

    return output;
}

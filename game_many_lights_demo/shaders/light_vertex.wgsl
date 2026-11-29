struct Ubo {
    mvp: mat4x4<f32>,
}

@group(0) @binding(0) var<uniform> ubo: Ubo;

struct VsInput {
    @location(0) unit_pos: vec2<f32>,
    @location(1) pos: vec2<f32>,
    @location(2) size: vec2<f32>,
    @location(4) color: vec4<f32>,
    @location(5) rotation: f32,
}

struct VsOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) offset: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) instance: u32,
    @location(3) @interpolate(flat) light_reach: f32,
    @location(4) @interpolate(flat) beam_direction: vec2<f32>,
}

@vertex
fn main(input: VsInput, @builtin(instance_index) instance: u32) -> VsOutput {
    var output: VsOutput;

    let world = input.pos + input.size * input.unit_pos;
    let center = input.pos + input.size * 0.5;

    output.position = ubo.mvp * vec4<f32>(world, 0.0, 1.0);
    output.offset = world - center;
    output.color = input.color;
    output.instance = instance;
    output.light_reach = input.size.x * 0.5;
    output.beam_direction = vec2<f32>(cos(input.rotation), sin(input.rotation));

    return output;
}

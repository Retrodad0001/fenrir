@group(1) @binding(0) var<storage, read> distances: array<f32>;

struct LightUniform {
    direction_count: u32,
    first_row: u32,
    beam_cosine: f32,
}

@group(2) @binding(0) var<uniform> light_uniform: LightUniform;

const BEAM_EDGE: f32 = 0.05;
const TAU: f32 = 6.28318530718;

struct PsInput {
    @location(0) offset: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) instance: u32,
    @location(3) @interpolate(flat) light_reach: f32,
    @location(4) @interpolate(flat) beam_direction: vec2<f32>,
}

@fragment
fn main(input: PsInput) -> @location(0) vec4<f32> {
    let reach = length(input.offset);
    if (reach >= input.light_reach) {
        return vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }

    var beam = 1.0;
    let beam_cosine = light_uniform.beam_cosine;
    if (beam_cosine > -1.0) {
        let along = dot(input.offset, input.beam_direction) / max(reach, 0.0001);
        beam = smoothstep(beam_cosine, beam_cosine + BEAM_EDGE, along);
        if (beam <= 0.0) {
            return vec4<f32>(0.0, 0.0, 0.0, 0.0);
        }
    }

    let count = light_uniform.direction_count;
    let turn = fract(atan2(input.offset.y, input.offset.x) / TAU + 1.0);
    let direction = min(u32(turn * f32(count)), count - 1u);
    let row = (light_uniform.first_row + input.instance) * count;
    var weights = array<f32, 5>(1.0, 4.0, 6.0, 4.0, 1.0);
    var lit = 0.0;
    for (var tap = 0u; tap < 5u; tap++) {
        let neighbor = (direction + count + tap - 2u) % count;
        if (reach <= distances[row + neighbor]) {
            lit += weights[tap];
        }
    }
    let ratio = reach * reach / (input.light_reach * input.light_reach);
    let falloff = (1.0 - ratio) * (1.0 - ratio);

    return vec4<f32>(input.color.rgb * input.color.a * falloff * beam * lit / 16.0, 1.0);
}

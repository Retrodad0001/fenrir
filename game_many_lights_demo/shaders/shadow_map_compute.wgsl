@group(0) @binding(0) var wall_picture: texture_2d<f32>;
@group(0) @binding(1) var wall_sampler: sampler;
@group(0) @binding(2) var<storage, read> light_instances: array<f32>;
@group(1) @binding(0) var<storage, read_write> distances: array<f32>;

struct ShadowMapParameters {
    light_count: u32,
    direction_count: u32,
    ray_step: f32,
    first_row: u32,
    beam_cosine: f32,
}

@group(2) @binding(0) var<uniform> parameters: ShadowMapParameters;

const FLOATS_PER_INSTANCE: u32 = 16u;
const ROTATION_FLOAT: u32 = 12u;
const TAU: f32 = 6.28318530718;

@compute @workgroup_size(64, 1, 1)
fn main(@builtin(global_invocation_id) invocation: vec3<u32>) {
    let index = invocation.x;
    let direction_count = parameters.direction_count;
    if (index >= parameters.light_count * direction_count) {
        return;
    }

    let light = index / direction_count;
    let direction = index % direction_count;
    let row = parameters.first_row * direction_count + index;
    let base = light * FLOATS_PER_INSTANCE;
    let corner = vec2<f32>(light_instances[base], light_instances[base + 1u]);
    let size = vec2<f32>(light_instances[base + 2u], light_instances[base + 3u]);
    let center = corner + size * 0.5;
    let angle = (f32(direction) + 0.5) / f32(direction_count) * TAU;
    let ray = vec2<f32>(cos(angle), sin(angle));
    let light_reach = size.x * 0.5;

    let beam_cosine = parameters.beam_cosine;
    if (beam_cosine > -1.0) {
        let beam_angle = light_instances[base + ROTATION_FLOAT];
        let beam = vec2<f32>(cos(beam_angle), sin(beam_angle));
        let apart = acos(clamp(dot(ray, beam), -1.0, 1.0));
        let margin = 3.0 * TAU / f32(direction_count);
        if (apart > acos(beam_cosine) + margin) {
            distances[row] = 0.0;
            return;
        }
    }

    let picture_size = vec2<i32>(textureDimensions(wall_picture));

    var reach = light_reach;
    var traveled = parameters.ray_step;
    loop {
        if (traveled >= light_reach) {
            break;
        }

        let spot = vec2<i32>(floor(center + ray * traveled));
        if (any(spot < vec2<i32>(0, 0)) || any(spot >= picture_size)) {
            reach = traveled;
            break;
        }

        let uv = (vec2<f32>(spot) + 0.5) / vec2<f32>(picture_size);
        if (textureSampleLevel(wall_picture, wall_sampler, uv, 0.0).r > 0.5) {
            reach = traveled;
            break;
        }

        traveled += parameters.ray_step;
    }
    distances[row] = reach;
}

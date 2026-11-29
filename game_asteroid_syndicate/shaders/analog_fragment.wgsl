@group(1) @binding(0) var frame: texture_2d_array<f32>;
@group(1) @binding(1) var frame_sampler: sampler;

struct AnalogUniform {
    curvature: f32,
    scanlines: f32,
    chromatic_shift: f32,
    mask: f32,
    jitter: f32,
    noise: f32,
    bleed: f32,
    glow: f32,
    blackout: f32,
    rolling_band: f32,
    seconds: f32,
}

@group(0) @binding(0) var<uniform> analog: AnalogUniform;

struct PsInput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

const LUMA: vec3<f32> = vec3<f32>(0.299, 0.587, 0.114);
const TAU: f32 = 6.2831853;
const SCANLINE_PERIOD: f32 = 2.0;
const GLOW_THRESHOLD: f32 = 0.6;
const GLOW_RADIUS_NEAR: f32 = 3.0;
const GLOW_RADIUS_FAR: f32 = 6.0;
const GLOW_SAMPLES: i32 = 8;
const ROLLING_BAND_SPEED: f32 = 0.15;
const ROLLING_BAND_WIDTH: f32 = 0.08;
const FRAME_LAYER: u32 = 0u;
const FRAME_LEVEL: f32 = 0.0;

fn hash(value: vec2<f32>) -> f32 {
    return fract(sin(dot(value, vec2<f32>(12.9898, 78.233))) * 43758.5453);
}

fn sample_frame(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(frame, frame_sampler, uv, FRAME_LAYER, FRAME_LEVEL).rgb;
}

@fragment
fn main(input: PsInput) -> @location(0) vec4<f32> {
    let dimensions = vec2<f32>(textureDimensions(frame));
    let width = dimensions.x;
    let height = dimensions.y;
    let texel = vec2<f32>(1.0 / width, 1.0 / height);

    var centered = input.uv * 2.0 - 1.0;
    centered += centered * centered.yx * centered.yx * analog.curvature;
    var uv = centered * 0.5 + 0.5;
    if (any(uv < vec2<f32>(0.0, 0.0)) || any(uv > vec2<f32>(1.0, 1.0))) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }

    let line_pair = floor(uv.y * height * 0.5);
    let wobble = sin(uv.y * 9.0 + analog.seconds * 1.7) * 0.6 + sin(uv.y * 63.0 - analog.seconds * 4.3) * 0.25;
    let tear = (hash(vec2<f32>(line_pair, floor(analog.seconds * 24.0))) - 0.5) * 0.6;
    uv.x += (wobble + tear) * analog.jitter * texel.x;

    let shift = centered * analog.chromatic_shift * texel;
    let center = sample_frame(uv);
    var color = vec3<f32>(sample_frame(uv + shift).r, center.g, sample_frame(uv - shift).b);

    let smear_step = vec2<f32>(analog.bleed * texel.x, 0.0);
    let smear = (center + sample_frame(uv - smear_step) + sample_frame(uv - 2.0 * smear_step)) / 3.0;
    color += (smear - vec3<f32>(dot(smear, LUMA))) - (center - vec3<f32>(dot(center, LUMA)));

    var bloom = vec3<f32>(0.0, 0.0, 0.0);
    for (var index: i32 = 0; index < GLOW_SAMPLES; index++) {
        let angle = f32(index) * TAU / f32(GLOW_SAMPLES);
        let radius = select(GLOW_RADIUS_FAR, GLOW_RADIUS_NEAR, index % 2 == 0);
        let neighbor = sample_frame(uv + vec2<f32>(cos(angle), sin(angle)) * radius * texel);
        bloom += max(neighbor - vec3<f32>(GLOW_THRESHOLD), vec3<f32>(0.0));
    }
    color += bloom * analog.glow / f32(GLOW_SAMPLES) * 2.0;

    let row = uv.y * height;
    color *= 1.0 - analog.scanlines * (0.5 + 0.5 * cos(row * TAU / SCANLINE_PERIOD));

    let column = floor(input.position.x) % 3.0;
    let phosphor = 0.5 + 0.5 * saturate(1.0 - abs(vec3<f32>(column) - vec3<f32>(0.0, 1.0, 2.0)));
    color *= mix(vec3<f32>(1.0, 1.0, 1.0), phosphor * 1.25, analog.mask);

    color += vec3<f32>((hash(input.position.xy + fract(analog.seconds) * 113.0) - 0.5) * analog.noise);

    let band = smoothstep(0.0, ROLLING_BAND_WIDTH, abs(fract(uv.y - analog.seconds * ROLLING_BAND_SPEED) - 0.5));
    color *= mix(1.0, band, analog.rolling_band);

    let tunnel = (input.uv - 0.5) * vec2<f32>(width / height, 1.0);
    let inner = (1.0 - analog.blackout) * 0.75;
    let darkness = smoothstep(inner, inner + 0.55, length(tunnel)) * saturate(analog.blackout * 3.0);
    color = mix(color, vec3<f32>(dot(color, LUMA)), darkness * 0.5) * (1.0 - darkness);

    return vec4<f32>(saturate(color), 1.0);
}

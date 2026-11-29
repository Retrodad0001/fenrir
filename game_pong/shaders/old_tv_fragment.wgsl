@group(1) @binding(0) var frame: texture_2d_array<f32>;
@group(1) @binding(1) var frame_sampler: sampler;

const FRAME_LAYER: u32 = 0u;

struct PsInput {
    @location(0) uv: vec2<f32>,
    @location(1) seconds: f32,
}

@fragment
fn main(input: PsInput) -> @location(0) vec4<f32> {
    let picture = textureSample(frame, frame_sampler, input.uv, FRAME_LAYER).rgb;
    let gray = dot(picture, vec3<f32>(0.299, 0.587, 0.114));

    let scanline = 0.85 + 0.15 * sin(input.uv.y * 1080.0 * 3.14159);

    let noise = fract(sin(dot(input.uv * (input.seconds + 1.0), vec2<f32>(12.9898, 78.233))) * 43758.5453);

    let band = smoothstep(0.0, 0.08, abs(fract(input.uv.y - input.seconds * 0.15) - 0.5));

    let centered = input.uv - 0.5;
    let vignette = 1.0 - dot(centered, centered) * 0.9;

    let value = saturate(gray * scanline * vignette * band + noise * 0.08);

    return vec4<f32>(value, value, value, 1.0);
}

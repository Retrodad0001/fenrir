struct VsOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn main(@builtin(vertex_index) vertex_id: u32) -> VsOutput {
    var output: VsOutput;

    let corner = vec2<f32>(f32((vertex_id << 1u) & 2u), f32(vertex_id & 2u));

    output.position = vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
    output.uv = vec2<f32>(corner.x, 1.0 - corner.y);

    return output;
}

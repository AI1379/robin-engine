@group(0) @binding(0) var atlas: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;

struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) tint: vec4f,
}

@vertex
fn vs(@location(0) pos: vec2f, @location(1) uv: vec2f, @location(2) tint: vec4f) -> Varyings {
    // Convert the UI palette to the linear space used for blending.
    let rgb = select(pow((tint.rgb + 0.055) / 1.055, vec3f(2.4)),
                     tint.rgb / 12.92, tint.rgb <= vec3f(0.04045));
    return Varyings(vec4f(pos, 0.0, 1.0), uv, vec4f(rgb, tint.a));
}

@fragment
fn fs(in: Varyings) -> @location(0) vec4f {
    return textureSample(atlas, linear_sampler, in.uv) * in.tint;
}

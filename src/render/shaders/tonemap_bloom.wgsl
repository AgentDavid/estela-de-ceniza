// ============================================================================
// ESTELA DE CENIZA — HDR Bloom + ACES Filmic Tonemapping + sRGB Output
// ============================================================================

struct PostUniforms {
    params: vec4<f32>, // x=disp_w, y=disp_h, z=exposure, w=bloom_intensity
    fx: vec4<f32>,     // x=vignette, y=boost_warp, z=chromatic_aberration, w=time
};

@group(0) @binding(0) var<uniform> post: PostUniforms;
@group(0) @binding(1) var tex_hdr: texture_2d<f32>;
@group(0) @binding(2) var samp_linear: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_fullscreen(@builtin(vertex_index) vid: u32) -> VsOut {
    let p = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0)
    );
    var out: VsOut;
    out.pos = vec4<f32>(p[vid], 0.0, 1.0);
    out.uv = vec2<f32>(p[vid].x * 0.5 + 0.5, 0.5 - p[vid].y * 0.5);
    return out;
}

fn bright_pass(c: vec3<f32>) -> vec3<f32> {
    let lum = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    let soft = max(lum - 0.92, 0.0);
    let contrib = soft / max(lum, 1e-4);
    return c * min(contrib, 1.5);
}

fn aces_filmic(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn linear_to_srgb(c: vec3<f32>) -> vec3<f32> {
    let lo = c * 12.92;
    let hi = 1.055 * pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(hi, lo, c <= vec3<f32>(0.0031308));
}

@fragment
fn fs_tonemap(in: VsOut) -> @location(0) vec4<f32> {
    let inv = 1.0 / max(post.params.xy, vec2<f32>(1.0));
    let center_d = in.uv - vec2<f32>(0.5);
    let ca = (post.fx.z + post.fx.y * 0.0032) * length(center_d);

    let r = textureSampleLevel(tex_hdr, samp_linear, in.uv + center_d * ca, 0.0).r;
    let g = textureSampleLevel(tex_hdr, samp_linear, in.uv, 0.0).g;
    let b = textureSampleLevel(tex_hdr, samp_linear, in.uv - center_d * ca, 0.0).b;
    var hdr = vec3<f32>(r, g, b);

    // 12-tap dual-radius HDR bloom for engine thrusters, mining beams, sun glint and pad beacons
    let offsets = array<vec2<f32>, 8>(
        vec2<f32>( 1.0,  0.0), vec2<f32>(-1.0,  0.0),
        vec2<f32>( 0.0,  1.0), vec2<f32>( 0.0, -1.0),
        vec2<f32>( 0.7,  0.7), vec2<f32>(-0.7,  0.7),
        vec2<f32>( 0.7, -0.7), vec2<f32>(-0.7, -0.7)
    );
    var bloom = vec3<f32>(0.0);
    for (var i = 0; i < 8; i = i + 1) {
        let s1 = textureSampleLevel(tex_hdr, samp_linear, in.uv + offsets[i] * inv * 3.5, 0.0).rgb;
        let s2 = textureSampleLevel(tex_hdr, samp_linear, in.uv + offsets[i] * inv * 11.0, 0.0).rgb;
        bloom = bloom + bright_pass(s1) * 0.65 + bright_pass(s2) * 0.35;
    }
    bloom = bloom * (1.0 / 8.0);
    hdr = hdr + bloom * (post.params.w + post.fx.y * 0.14);

    // Subtle cinematic vignette (tightens slightly during afterburner boost)
    let vig = 1.0 - smoothstep(0.45, 1.05, length(center_d * vec2<f32>(1.15, 1.0))) * (post.fx.x + post.fx.y * 0.18);
    hdr = hdr * post.params.z * max(vig, 0.55);

    let mapped = aces_filmic(hdr);
    let srgb = linear_to_srgb(mapped);
    return vec4<f32>(srgb, 1.0);
}

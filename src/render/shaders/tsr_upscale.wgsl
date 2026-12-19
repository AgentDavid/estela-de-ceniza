// ============================================================================
// ESTELA DE CENIZA — Temporal Super-Resolution (TSR / DLSS-compatible) Pass
// Performs:
//  - Unjittered internal-resolution sampling
//  - Motion-vector velocity dilation (nearest depth in 3x3)
//  - History reprojection at display resolution
//  - 3x3 YCoCg variance neighborhood clamping (zero ghosting during ship rolls)
//  - Adaptive RCAS contrast sharpening
// ============================================================================

struct UpscaleUniforms {
    resolution: vec4<f32>, // x=int_w, y=int_h, z=disp_w, w=disp_h
    params: vec4<f32>,     // x=jitter_x_px, y=jitter_y_px, z=history_valid, w=sharpen
    tuning: vec4<f32>,     // x=blend_alpha, y=motion_scale, z=frame_idx, w=mode_id
    _pad: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: UpscaleUniforms;
@group(0) @binding(1) var tex_color: texture_2d<f32>;
@group(0) @binding(2) var tex_velocity: texture_2d<f32>;
@group(0) @binding(3) var tex_history: texture_2d<f32>;
@group(0) @binding(4) var samp_linear: sampler;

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

fn rgb_to_ycocg(c: vec3<f32>) -> vec3<f32> {
    let y  =  0.25 * c.r + 0.5 * c.g + 0.25 * c.b;
    let co =  0.50 * c.r             - 0.50 * c.b;
    let cg = -0.25 * c.r + 0.5 * c.g - 0.25 * c.b;
    return vec3<f32>(y, co, cg);
}

fn ycocg_to_rgb(c: vec3<f32>) -> vec3<f32> {
    let t = c.x - c.z;
    return max(vec3<f32>(t + c.y, c.x + c.z, t - c.y), vec3<f32>(0.0));
}

@fragment
fn fs_tsr(in: VsOut) -> @location(0) vec4<f32> {
    let int_size = u.resolution.xy;
    let inv_int = 1.0 / max(int_size, vec2<f32>(1.0));
    let jitter_uv = u.params.xy * inv_int;
    let sample_uv = clamp(in.uv - jitter_uv, inv_int * 0.5, vec2<f32>(1.0) - inv_int * 0.5);

    let curr_rgb = textureSampleLevel(tex_color, samp_linear, sample_uv, 0.0).rgb;

    // 3x3 neighborhood stats in YCoCg + closest-depth velocity dilation
    var m1 = vec3<f32>(0.0);
    var m2 = vec3<f32>(0.0);
    var best_depth = 1e9;
    var best_vel = vec2<f32>(0.0);
    var cross_sum = vec3<f32>(0.0);

    let base_px = vec2<i32>(clamp(sample_uv * int_size, vec2<f32>(0.0), int_size - vec2<f32>(1.0)));
    let max_px = vec2<i32>(int_size) - vec2<i32>(1, 1);

    for (var dy = -1; dy <= 1; dy = dy + 1) {
        for (var dx = -1; dx <= 1; dx = dx + 1) {
            let p = clamp(base_px + vec2<i32>(dx, dy), vec2<i32>(0, 0), max_px);
            let s_rgb = textureLoad(tex_color, p, 0).rgb;
            let s_vel_d = textureLoad(tex_velocity, p, 0);
            let ycc = rgb_to_ycocg(s_rgb);
            m1 = m1 + ycc;
            m2 = m2 + ycc * ycc;
            if (s_vel_d.z < best_depth) {
                best_depth = s_vel_d.z;
                best_vel = s_vel_d.xy;
            }
            if ((abs(dx) + abs(dy)) == 1) {
                cross_sum = cross_sum + s_rgb;
            }
        }
    }

    // Mild unsharp/RCAS contrast boost for crisp metallic ship silhouettes
    let sharp = u.params.w;
    let avg_cross = cross_sum * 0.25;
    let curr_sharp = max(curr_rgb + (curr_rgb - avg_cross) * (sharp * 0.85), vec3<f32>(0.0));

    let hist_valid = u.params.z > 0.5;
    let prev_uv = in.uv - best_vel;
    let in_bounds = prev_uv.x >= 0.0 && prev_uv.x <= 1.0 && prev_uv.y >= 0.0 && prev_uv.y <= 1.0;

    if (!hist_valid || !in_bounds) {
        return vec4<f32>(curr_sharp, 1.0);
    }

    let hist_rgb = textureSampleLevel(tex_history, samp_linear, prev_uv, 0.0).rgb;
    let hist_ycc = rgb_to_ycocg(hist_rgb);

    let mu = m1 / 9.0;
    let sigma = sqrt(max((m2 / 9.0) - mu * mu, vec3<f32>(0.0)));
    let gamma = 1.25;
    let clamped_hist_ycc = clamp(hist_ycc, mu - sigma * gamma, mu + sigma * gamma);
    let clamped_hist = ycocg_to_rgb(clamped_hist_ycc);

    let vel_mag = length(best_vel * u.resolution.zw);
    let base_alpha = u.tuning.x;
    let alpha = clamp(base_alpha + vel_mag * 0.015, base_alpha, 0.42);
    let resolved = mix(clamped_hist, curr_sharp, alpha);

    return vec4<f32>(max(resolved, vec3<f32>(0.0)), 1.0);
}

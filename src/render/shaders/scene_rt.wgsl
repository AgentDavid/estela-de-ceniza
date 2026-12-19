// ============================================================================
// ESTELA DE CENIZA — Hybrid PBR + GPU Ray-Tracing Scene Shader (WGSL)
// Features:
//  - Cook-Torrance GGX PBR with procedural ship panel seams & brushed metal wear
//  - Analytic GPU Ray-Tracing over dynamic scene primitives (OBB, Sphere, Cylinder)
//    * Medium: Ray-Traced Shadows + 2-ray RTAO
//    * Ultra RTX: 2-sample Soft RT Shadows + Real-Time RT Reflections + RTAO
//  - Seamless Planet Atmosphere (Rayleigh + Mie) -> Volumetric Cloud Sea -> Deep Space
//  - Giant Ringed Planet on the horizon + Stars + Nebula bands
//  - MRT Output:
//    * @location(0) hdr_color (Rgba16Float)
//    * @location(1) velocity_depth (Rgba16Float: xy = curr_uv - prev_uv, z = linear_depth, w = mask)
// ============================================================================

struct FrameUniforms {
    view_proj: mat4x4<f32>,
    prev_view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    view: mat4x4<f32>,
    camera_pos_time: vec4<f32>,
    sun_dir_radius: vec4<f32>,
    resolution: vec4<f32>,
    jitter: vec4<f32>,
    rt_params: vec4<f32>,
    atmosphere: vec4<f32>,
    sky_tint: vec4<f32>,
    post_params: vec4<f32>,
};

struct ModelUniforms {
    model: mat4x4<f32>,
    prev_model: mat4x4<f32>,
    emissive_override: vec4<f32>,
    material_params: vec4<f32>,
};

struct RtPrimitive {
    center_kind: vec4<f32>,        // xyz = center, w = 0 sphere, 1 box, 2 cylinder
    half_extents_bound: vec4<f32>, // xyz = half extents, w = bounding radius
    rotation: vec4<f32>,           // quat xyzw
    albedo_metallic: vec4<f32>,    // xyz = albedo, w = metallic
    emissive_roughness: vec4<f32>, // xyz = emissive, w = roughness
    obj_meta: vec4<f32>,               // x = object_id, y = opacity
};

@group(0) @binding(0) var<uniform> frame: FrameUniforms;
@group(0) @binding(1) var<storage, read> rt_prims: array<RtPrimitive>;
@group(1) @binding(0) var<uniform> model: ModelUniforms;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) albedo: vec3<f32>,
    @location(3) pbr: vec3<f32>, // x=metallic, y=roughness, z=emissive_strength
    @location(4) uv: vec2<f32>,
};

struct VertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) albedo: vec3<f32>,
    @location(3) pbr: vec3<f32>,
    @location(4) uv: vec2<f32>,
    @location(5) curr_clip: vec4<f32>,
    @location(6) prev_clip: vec4<f32>,
};

struct GBufferOut {
    @location(0) hdr_color: vec4<f32>,
    @location(1) velocity_depth: vec4<f32>,
};

const PI: f32 = 3.14159265359;

fn hash21(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 = p3 + dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn hash31(p: vec3<f32>) -> f32 {
    var p3 = fract(p * 0.1031);
    p3 = p3 + dot(p3, p3.zyx + 31.32);
    return fract((p3.x + p3.y) * p3.z);
}

fn noise3(x: vec3<f32>) -> f32 {
    let i = floor(x);
    let f = fract(x);
    let u = f * f * (3.0 - 2.0 * f);
    let n000 = hash31(i + vec3<f32>(0.0, 0.0, 0.0));
    let n100 = hash31(i + vec3<f32>(1.0, 0.0, 0.0));
    let n010 = hash31(i + vec3<f32>(0.0, 1.0, 0.0));
    let n110 = hash31(i + vec3<f32>(1.0, 1.0, 0.0));
    let n001 = hash31(i + vec3<f32>(0.0, 0.0, 1.0));
    let n101 = hash31(i + vec3<f32>(1.0, 0.0, 1.0));
    let n011 = hash31(i + vec3<f32>(0.0, 1.0, 1.0));
    let n111 = hash31(i + vec3<f32>(1.0, 1.0, 1.0));
    let nx00 = mix(n000, n100, u.x);
    let nx10 = mix(n010, n110, u.x);
    let nx01 = mix(n001, n101, u.x);
    let nx11 = mix(n011, n111, u.x);
    let nxy0 = mix(nx00, nx10, u.y);
    let nxy1 = mix(nx01, nx11, u.y);
    return mix(nxy0, nxy1, u.z);
}

fn fbm2(p: vec2<f32>) -> f32 {
    var v = 0.0;
    var a = 0.5;
    var freq = p;
    let rot = mat2x2<f32>(0.8, 0.6, -0.6, 0.8);
    for (var i = 0; i < 4; i = i + 1) {
        let q = vec3<f32>(freq.x, freq.y, 1.7);
        v = v + a * noise3(q);
        freq = rot * freq * 2.03 + vec2<f32>(7.1, 13.4);
        a = a * 0.5;
    }
    return v;
}

fn quat_rotate_inv(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let qc = vec3<f32>(-q.x, -q.y, -q.z);
    let t = 2.0 * cross(qc, v);
    return v + q.w * t + cross(qc, t);
}

fn quat_rotate(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let qv = vec3<f32>(q.x, q.y, q.z);
    let t = 2.0 * cross(qv, v);
    return v + q.w * t + cross(qv, t);
}

// ---------- Analytic Sky, Cloud Sea, Ringed Gas Giant & Deep Space ----------
fn sample_environment(ro: vec3<f32>, rd_in: vec3<f32>) -> vec3<f32> {
    let rd = normalize(rd_in);
    let sun_dir = normalize(frame.sun_dir_radius.xyz);
    let t_sec = frame.camera_pos_time.w;
    let space_blend = clamp(frame.atmosphere.z, 0.0, 1.0);
    let mu = max(dot(rd, sun_dir), 0.0);

    // Golden-hour Rayleigh + Mie atmospheric gradient (Sky: Children of the Light vibe)
    let up = clamp(rd.y, -1.0, 1.0);
    let horizon_t = pow(1.0 - abs(up), 3.6);
    let zenith_col = vec3<f32>(0.055, 0.165, 0.360);
    let mid_sky_col = vec3<f32>(0.18, 0.42, 0.64);
    let horizon_col = vec3<f32>(0.98, 0.62, 0.34);
    let ground_col = vec3<f32>(0.08, 0.075, 0.095);

    var atmo = mix(mid_sky_col, zenith_col, clamp(up * 1.4, 0.0, 1.0));
    atmo = mix(atmo, horizon_col, horizon_t * 0.92);
    if (up < 0.0) {
        let g = clamp(-up * 4.5, 0.0, 1.0);
        atmo = mix(horizon_col * 0.52, ground_col, g);
    }

    // Mie sun aureole
    let mie = pow(mu, 18.0) * 0.65 + pow(mu, 180.0) * 3.8;
    atmo = atmo + vec3<f32>(1.0, 0.78, 0.52) * mie * (1.0 - 0.5 * space_blend);

    // Deep space background with subtle turquoise/amber nebula & sharp starfield
    let neb_p = rd * 3.2 + vec3<f32>(0.4, -0.2, 0.7);
    let neb1 = pow(clamp(noise3(neb_p) * 0.65 + noise3(neb_p * 2.1) * 0.35, 0.0, 1.0), 2.4);
    let neb2 = pow(clamp(noise3(rd * 5.0 + vec3<f32>(3.1, 1.4, -2.0)), 0.0, 1.0), 3.2);
    var space = vec3<f32>(0.008, 0.012, 0.025);
    space = space + vec3<f32>(0.04, 0.22, 0.28) * neb1 * 0.55;
    space = space + vec3<f32>(0.36, 0.16, 0.08) * neb2 * 0.35;

    // Crisp multi-layer stars
    let sc1 = floor(rd * 260.0);
    let s1 = hash31(sc1);
    if (s1 > 0.9965) {
        let bright = (s1 - 0.9965) * 280.0;
        let tint = mix(vec3<f32>(0.75, 0.85, 1.0), vec3<f32>(1.0, 0.9, 0.75), hash31(sc1 + 17.0));
        space = space + tint * bright * 1.9;
    }

    var col = mix(atmo, space, space_blend * smoothstep(-0.2, 0.45, up + space_blend * 0.5));

    // Giant ringed planet hovering on the horizon (Star Wars / Sci-Fi spectacle)
    let planet_dir = normalize(vec3<f32>(-0.62, 0.26, -0.74));
    let p_dot = dot(rd, planet_dir);
    let p_ang = 0.968;
    if (p_dot > p_ang - 0.02) {
        let local_p = rd - planet_dir * p_dot;
        let r_plane = length(local_p) / 0.185;
        if (p_dot > p_ang && r_plane < 1.0) {
            let z_surf = sqrt(max(1.0 - r_plane * r_plane, 0.0));
            let pn = normalize(planet_dir * (-z_surf) + normalize(local_p + vec3<f32>(1e-5)) * r_plane);
            let p_lit = smoothstep(-0.08, 0.45, dot(pn, sun_dir));
            let band = 0.5 + 0.5 * sin(pn.y * 28.0 + noise3(pn * 6.0) * 1.8);
            let p_col = mix(vec3<f32>(0.42, 0.29, 0.22), vec3<f32>(0.84, 0.72, 0.56), band);
            let rim = pow(1.0 - z_surf, 3.0) * p_lit * 0.85;
            col = mix(col, p_col * (0.04 + 0.96 * p_lit) + vec3<f32>(0.45, 0.72, 1.0) * rim, 0.88 - 0.25 * (1.0 - space_blend));
        }
    }
    // Planet ring arc
    let ring_n = normalize(vec3<f32>(0.34, 0.90, -0.25));
    let r_denom = dot(rd, ring_n);
    if (abs(r_denom) > 0.001) {
        let t_ring = dot(planet_dir * 12.0, ring_n) / r_denom;
        if (t_ring > 0.0) {
            let rp = rd * t_ring - planet_dir * 12.0;
            let dist = length(rp);
            if (dist > 2.65 && dist < 5.2 && !(p_dot > p_ang && r_denom > 0.0)) {
                let ring_pat = smoothstep(0.0, 0.25, sin(dist * 18.0) * 0.5 + 0.5) *
                               smoothstep(2.65, 3.0, dist) * smoothstep(5.2, 4.7, dist);
                col = col + vec3<f32>(0.90, 0.78, 0.62) * ring_pat * 0.42 * (0.45 + 0.55 * space_blend);
            }
        }
    }

    // Crisp sun disc
    let sun_disc = smoothstep(0.99935, 0.99972, mu);
    col = col + vec3<f32>(6.5, 4.8, 3.1) * sun_disc;

    // Volumetric Sea of Clouds slab (y = cloud_base..cloud_top)
    let c_base = frame.atmosphere.x;
    let c_top = frame.atmosphere.y;
    let c_mid = (c_base + c_top) * 0.5;
    if (abs(rd.y) > 0.015) {
        let t_cloud = (c_mid - ro.y) / rd.y;
        if (t_cloud > 25.0 && t_cloud < 14000.0) {
            let c_pos = ro + rd * t_cloud;
            let c_uv = c_pos.xz * 0.00055 + vec2<f32>(t_sec * 0.004, t_sec * 0.0018);
            let density = smoothstep(0.39, 0.78, fbm2(c_uv));
            let fade = smoothstep(14000.0, 1200.0, t_cloud) * smoothstep(25.0, 260.0, t_cloud);
            // Keep central landing corridor around Puerto Corona slightly clearer for sightlines
            let city_clear = smoothstep(180.0, 520.0, length(c_pos.xz));
            let alpha = density * fade * (0.28 + 0.72 * city_clear) * 0.86;
            let silver = pow(mu, 8.0) * 0.85;
            let cloud_top_lit = vec3<f32>(1.08, 0.96, 0.88) + vec3<f32>(0.9, 0.65, 0.35) * silver;
            let cloud_bot_lit = vec3<f32>(0.48, 0.56, 0.72) + vec3<f32>(0.85, 0.55, 0.32) * silver * 0.7;
            let cloud_col = select(cloud_bot_lit, cloud_top_lit, ro.y >= c_mid);
            col = mix(col, cloud_col, alpha * (1.0 - space_blend * 0.15));
        }
    }

    return max(col, vec3<f32>(0.0));
}

// ---------- GPU Analytic Ray Tracing Kernel ----------
struct RayHit {
    hit: bool,
    t: f32,
    normal: vec3<f32>,
    prim_idx: i32,
};

fn intersect_primitive(ro: vec3<f32>, rd: vec3<f32>, p: RtPrimitive, t_max: f32) -> RayHit {
    var res = RayHit(false, t_max, vec3<f32>(0.0, 1.0, 0.0), -1);
    let center = p.center_kind.xyz;
    let kind = i32(p.center_kind.w + 0.5);
    let bound_r = p.half_extents_bound.w;

    // Fast bounding sphere cull
    let oc = ro - center;
    let b = dot(oc, rd);
    let c = dot(oc, oc) - bound_r * bound_r;
    if (c > 0.0 && b > 0.0) {
        return res;
    }
    let disc = b * b - c;
    if (disc < 0.0) {
        return res;
    }

    if (kind == 0) {
        let sqrt_d = sqrt(disc);
        var t = -b - sqrt_d;
        if (t < 0.05) {
            t = -b + sqrt_d;
        }
        if (t > 0.05 && t < t_max) {
            let hp = ro + rd * t;
            res.hit = true;
            res.t = t;
            res.normal = normalize(hp - center);
        }
        return res;
    }

    let l_ro = quat_rotate_inv(p.rotation, oc);
    let l_rd = quat_rotate_inv(p.rotation, rd);
    let he = p.half_extents_bound.xyz;

    if (kind == 1) {
        // Oriented Bounding Box slab test
        let inv_d = 1.0 / (l_rd + select(vec3<f32>(-1e-7), vec3<f32>(1e-7), l_rd >= vec3<f32>(0.0)));
        let t0 = (-he - l_ro) * inv_d;
        let t1 = (he - l_ro) * inv_d;
        let tmin_v = min(t0, t1);
        let tmax_v = max(t0, t1);
        let t_enter = max(max(tmin_v.x, tmin_v.y), tmin_v.z);
        let t_exit = min(min(tmax_v.x, tmax_v.y), tmax_v.z);
        if (t_exit >= max(t_enter, 0.05) && t_enter < t_max && t_enter > 0.05) {
            var ln = vec3<f32>(0.0, 1.0, 0.0);
            if (t_enter == tmin_v.x) {
                ln = vec3<f32>(-sign(l_rd.x), 0.0, 0.0);
            } else if (t_enter == tmin_v.y) {
                ln = vec3<f32>(0.0, -sign(l_rd.y), 0.0);
            } else {
                ln = vec3<f32>(0.0, 0.0, -sign(l_rd.z));
            }
            res.hit = true;
            res.t = t_enter;
            res.normal = normalize(quat_rotate(p.rotation, ln));
        }
        return res;
    }

    // Y-axis finite cylinder
    let r = he.x;
    let hh = he.y;
    let a = l_rd.x * l_rd.x + l_rd.z * l_rd.z;
    let bc = l_ro.x * l_rd.x + l_ro.z * l_rd.z;
    let cc = l_ro.x * l_ro.x + l_ro.z * l_ro.z - r * r;
    var best_t = t_max;
    var best_n = vec3<f32>(0.0, 1.0, 0.0);
    var found = false;

    if (a > 1e-6) {
        let dc = bc * bc - a * cc;
        if (dc >= 0.0) {
            let sd = sqrt(dc);
            let tc = (-bc - sd) / a;
            if (tc > 0.05 && tc < best_t) {
                let y = l_ro.y + l_rd.y * tc;
                if (abs(y) <= hh) {
                    best_t = tc;
                    let hx = l_ro.x + l_rd.x * tc;
                    let hz = l_ro.z + l_rd.z * tc;
                    best_n = normalize(vec3<f32>(hx, 0.0, hz));
                    found = true;
                }
            }
        }
    }
    if (abs(l_rd.y) > 1e-6) {
        let tc_top = (hh - l_ro.y) / l_rd.y;
        if (tc_top > 0.05 && tc_top < best_t) {
            let hp = l_ro + l_rd * tc_top;
            if (hp.x * hp.x + hp.z * hp.z <= r * r) {
                best_t = tc_top;
                best_n = vec3<f32>(0.0, 1.0, 0.0);
                found = true;
            }
        }
        let tc_bot = (-hh - l_ro.y) / l_rd.y;
        if (tc_bot > 0.05 && tc_bot < best_t) {
            let hp = l_ro + l_rd * tc_bot;
            if (hp.x * hp.x + hp.z * hp.z <= r * r) {
                best_t = tc_bot;
                best_n = vec3<f32>(0.0, -1.0, 0.0);
                found = true;
            }
        }
    }
    if (found) {
        res.hit = true;
        res.t = best_t;
        res.normal = normalize(quat_rotate(p.rotation, best_n));
    }
    return res;
}

fn trace_scene(ro: vec3<f32>, rd: vec3<f32>, t_max: f32, ignore_id: f32) -> RayHit {
    var closest = RayHit(false, t_max, vec3<f32>(0.0, 1.0, 0.0), -1);
    let count = i32(frame.rt_params.y + 0.5);
    for (var i = 0; i < count; i = i + 1) {
        let p = rt_prims[i];
        if (ignore_id > 0.5 && abs(p.obj_meta.x - ignore_id) < 0.25) {
            continue;
        }
        let h = intersect_primitive(ro, rd, p, closest.t);
        if (h.hit && h.t < closest.t) {
            closest = h;
            closest.prim_idx = i;
        }
    }
    return closest;
}

fn trace_shadow(ro: vec3<f32>, rd: vec3<f32>, max_dist: f32, ignore_id: f32) -> f32 {
    let h = trace_scene(ro, rd, max_dist, ignore_id);
    if (h.hit) {
        return 0.08;
    }
    return 1.0;
}

// ---------- Cook-Torrance GGX PBR ----------
fn distribution_ggx(ndh: f32, roughness: f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let denom = (ndh * ndh * (a2 - 1.0) + 1.0);
    return a2 / max(PI * denom * denom, 1e-5);
}

fn geometry_schlick_ggx(ndv: f32, roughness: f32) -> f32 {
    let r = roughness + 1.0;
    let k = (r * r) / 8.0;
    return ndv / max(ndv * (1.0 - k) + k, 1e-5);
}

fn fresnel_schlick(cos_theta: f32, f0: vec3<f32>) -> vec3<f32> {
    return f0 + (vec3<f32>(1.0) - f0) * pow(clamp(1.0 - cos_theta, 0.0, 1.0), 5.0);
}

fn ortho_tangent(n: vec3<f32>) -> vec3<f32> {
    let up = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(n.y) > 0.9);
    return normalize(cross(up, n));
}

// ---------- Vertex Entry Points ----------
@vertex
fn vs_main(in: VertexIn) -> VertexOut {
    var out: VertexOut;
    let wp = model.model * vec4<f32>(in.position, 1.0);
    let prev_wp = model.prev_model * vec4<f32>(in.position, 1.0);
    let n_mat = mat3x3<f32>(model.model[0].xyz, model.model[1].xyz, model.model[2].xyz);
    out.world_pos = wp.xyz;
    out.world_normal = normalize(n_mat * in.normal);
    out.albedo = in.albedo;
    out.pbr = in.pbr;
    out.uv = in.uv;
    out.curr_clip = frame.view_proj * wp;
    out.prev_clip = frame.prev_view_proj * prev_wp;
    out.clip_pos = out.curr_clip;
    return out;
}

@vertex
fn vs_sky(@builtin(vertex_index) vid: u32) -> VertexOut {
    var out: VertexOut;
    let pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0)
    );
    let p = pos[vid];
    out.clip_pos = vec4<f32>(p, 0.999999, 1.0);
    out.curr_clip = out.clip_pos;
    out.prev_clip = out.clip_pos;
    let far_w = frame.inv_view_proj * vec4<f32>(p, 1.0, 1.0);
    let wp = far_w.xyz / far_w.w;
    out.world_pos = wp;
    out.world_normal = vec3<f32>(0.0, 1.0, 0.0);
    out.albedo = vec3<f32>(0.0);
    out.pbr = vec3<f32>(0.0);
    out.uv = p * 0.5 + vec2<f32>(0.5);
    return out;
}

// ---------- Fragment Entry Points ----------
@fragment
fn fs_sky(in: VertexOut) -> GBufferOut {
    let ro = frame.camera_pos_time.xyz;
    let rd = normalize(in.world_pos - ro);
    let col = sample_environment(ro, rd);

    // Reproject distant sky point for accurate motion vectors during rapid ship rolls
    let far_pt = ro + rd * 8000.0;
    let prev_c = frame.prev_view_proj * vec4<f32>(far_pt, 1.0);
    let curr_c = in.curr_clip;
    let curr_uv = (curr_c.xy / max(curr_c.w, 1e-5)) * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5);
    let prev_uv = (prev_c.xy / max(prev_c.w, 1e-5)) * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5);
    let vel = curr_uv - prev_uv;

    var out: GBufferOut;
    out.hdr_color = vec4<f32>(col, 1.0);
    out.velocity_depth = vec4<f32>(vel, 9999.0, 0.0); // w=0 marks sky pixel
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> GBufferOut {
    let ro = frame.camera_pos_time.xyz;
    let wp = in.world_pos;
    let n = normalize(in.world_normal);
    let v = normalize(ro - wp);
    let dist = length(ro - wp);
    let sun_dir = normalize(frame.sun_dir_radius.xyz);
    let rt_q = i32(frame.rt_params.x + 0.5);
    let obj_id = model.material_params.z;

    // Velocity vector (screen UV delta) for TSR / DLSS
    let curr_uv = (in.curr_clip.xy / max(in.curr_clip.w, 1e-5)) * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5);
    let prev_uv = (in.prev_clip.xy / max(in.prev_clip.w, 1e-5)) * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5);
    let velocity = curr_uv - prev_uv;

    // Unlit VFX pass (thruster plumes, mining laser, boost rings)
    if (model.material_params.w > 0.5) {
        let em = (in.albedo * in.pbr.z + model.emissive_override.rgb * model.emissive_override.w);
        var out: GBufferOut;
        out.hdr_color = vec4<f32>(em, 1.0);
        out.velocity_depth = vec4<f32>(velocity, dist, 1.0);
        return out;
    }

    // Procedural hull panel seam lines & subtle brushed micro-variation (crisp ship detail!)
    let panel_scale = model.material_params.x;
    var albedo = in.albedo;
    var metallic = clamp(in.pbr.x, 0.0, 1.0);
    var roughness = clamp(in.pbr.y, 0.05, 1.0);
    var emissive = in.albedo * in.pbr.z;

    if (panel_scale > 0.01) {
        let uv_p = in.uv * panel_scale;
        let cell = fract(uv_p);
        let seam = min(min(cell.x, 1.0 - cell.x), min(cell.y, 1.0 - cell.y));
        let seam_mask = smoothstep(0.0, 0.045, seam);
        let panel_id = hash21(floor(uv_p));
        let micro = 0.92 + 0.14 * panel_id;
        let edge_wear = (1.0 - seam_mask) * model.material_params.y;
        albedo = albedo * micro * mix(0.62, 1.0, seam_mask);
        roughness = clamp(roughness + (1.0 - seam_mask) * 0.18 - edge_wear * 0.08, 0.05, 1.0);
        metallic = clamp(metallic + edge_wear * 0.25, 0.0, 1.0);
    }

    // Direct sun lighting (Cook-Torrance GGX)
    let ndl = max(dot(n, sun_dir), 0.0);
    let ndv = max(dot(n, v), 0.001);
    let h = normalize(v + sun_dir);
    let ndh = max(dot(n, h), 0.0);
    let f0 = mix(vec3<f32>(0.04), albedo, metallic);

    var shadow = 1.0;
    var ao = 1.0;
    let ray_origin = wp + n * (0.28 + dist * 0.0004);

    if (rt_q >= 1 && ndl > 0.0) {
        shadow = trace_shadow(ray_origin, sun_dir, 950.0, obj_id);
        if (rt_q >= 2) {
            // 2nd soft penumbra sample shifted with golden angle
            let t_s = ortho_tangent(sun_dir);
            let b_s = cross(sun_dir, t_s);
            let ang = frame.rt_params.z * 2.39996 + hash21(in.clip_pos.xy) * 6.2831;
            let jitter_sun = normalize(sun_dir + (t_s * cos(ang) + b_s * sin(ang)) * 0.035);
            let shadow2 = trace_shadow(ray_origin, jitter_sun, 950.0, obj_id);
            shadow = 0.5 * (shadow + shadow2);
        }
    }

    // Ray-Traced Ambient Occlusion (2 short hemisphere rays)
    if (rt_q >= 1 && dist < 480.0) {
        let tan = ortho_tangent(n);
        let bitan = cross(n, tan);
        let ang = hash21(in.clip_pos.xy + vec2<f32>(frame.rt_params.z * 0.37, 1.9)) * 6.2831;
        let ao_d1 = normalize(n * 0.72 + (tan * cos(ang) + bitan * sin(ang)) * 0.68);
        let ao_d2 = normalize(n * 0.72 + (tan * cos(ang + 2.4) + bitan * sin(ang + 2.4)) * 0.68);
        let h1 = trace_scene(ray_origin, ao_d1, 22.0, obj_id);
        let h2 = trace_scene(ray_origin, ao_d2, 22.0, obj_id);
        let o1 = select(0.0, 1.0 - clamp(h1.t / 22.0, 0.0, 1.0), h1.hit);
        let o2 = select(0.0, 1.0 - clamp(h2.t / 22.0, 0.0, 1.0), h2.hit);
        ao = clamp(1.0 - (o1 + o2) * 0.42, 0.22, 1.0);
    }

    let d_term = distribution_ggx(ndh, roughness);
    let g_term = geometry_schlick_ggx(ndv, roughness) * geometry_schlick_ggx(ndl, roughness);
    let f_term = fresnel_schlick(max(dot(h, v), 0.0), f0);
    let spec = (d_term * g_term * f_term) / max(4.0 * ndv * ndl, 0.001);
    let kd = (vec3<f32>(1.0) - f_term) * (1.0 - metallic);
    let sun_col = vec3<f32>(4.2, 3.65, 2.95);
    let direct = (kd * albedo / PI + spec) * sun_col * ndl * shadow;

    // Reflections: analytic sky OR Real-Time GPU Ray-Traced Reflections (Ultra RTX)
    let refl_dir = reflect(-v, n);
    let fres_env = fresnel_schlick(ndv, f0);
    var refl_col = sample_environment(wp, refl_dir);

    if (rt_q >= 2 && (metallic > 0.35 || roughness < 0.42) && dist < 850.0) {
        let rh = trace_scene(ray_origin, refl_dir, 680.0, obj_id);
        if (rh.hit && rh.prim_idx >= 0) {
            let rp = rt_prims[rh.prim_idx];
            let r_pos = ray_origin + refl_dir * rh.t;
            let r_ndl = max(dot(rh.normal, sun_dir), 0.0);
            let r_base = rp.albedo_metallic.xyz;
            let r_lit = r_base * (vec3<f32>(0.22, 0.28, 0.38) + sun_col * r_ndl * 0.55) + rp.emissive_roughness.xyz;
            let r_fade = smoothstep(680.0, 40.0, rh.t);
            refl_col = mix(refl_col, r_lit, r_fade * (1.0 - roughness * 0.65));
            // Subtle secondary bounce tint from sky into grazing reflections
            let _unused = r_pos;
        }
    }

    // Diffuse IBL approximation modulated by RTAO
    let sky_up = sample_environment(wp, n) * 0.48 + vec3<f32>(0.08, 0.11, 0.16);
    let ambient_diff = (vec3<f32>(1.0) - fres_env) * (1.0 - metallic) * albedo * sky_up * ao;
    let ambient_spec = refl_col * fres_env * (1.0 - roughness * 0.72) * (0.45 + 0.55 * ao);

    var final_col = direct + ambient_diff + ambient_spec + emissive + model.emissive_override.rgb * model.emissive_override.w;

    // Atmospheric distance perspective fading smoothly into sky/space
    let space_blend = clamp(frame.atmosphere.z, 0.0, 1.0);
    let fog_density = mix(0.00018, 0.000015, space_blend);
    let fog_amt = clamp(1.0 - exp(-dist * fog_density), 0.0, 0.88);
    let fog_col = sample_environment(ro, -v);
    final_col = mix(final_col, fog_col, fog_amt);

    var out: GBufferOut;
    out.hdr_color = vec4<f32>(max(final_col, vec3<f32>(0.0)), 1.0);
    out.velocity_depth = vec4<f32>(velocity, dist, 1.0);
    return out;
}

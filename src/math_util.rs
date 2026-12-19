/// Halton low-discrepancy sequence element (1-indexed).
pub fn halton(index: u32, base: u32) -> f32 {
    let mut f = 1.0_f32;
    let mut r = 0.0_f32;
    let mut i = index;
    let b = base as f32;
    while i > 0 {
        f /= b;
        r += f * ((i % base) as f32);
        i /= base;
    }
    r
}

/// 16-phase Halton(2, 3) sub-pixel camera jitter in internal pixel units `[-0.5, 0.5]`.
pub fn halton_jitter_px(frame_index: u32) -> (f32, f32) {
    let phase = (frame_index % 16) + 1;
    (halton(phase, 2) - 0.5, halton(phase, 3) - 0.5)
}

/// Convert a Halton sub-pixel offset into NDC offset for the given internal viewport size.
pub fn jitter_px_to_ndc(jx_px: f32, jy_px: f32, width: u32, height: u32) -> (f32, f32) {
    let w = width.max(1) as f32;
    let h = height.max(1) as f32;
    (jx_px * 2.0 / w, -jy_px * 2.0 / h)
}

/// Right-handed perspective projection mapping depth to `[0, 1]` (Vulkan / DX12 / wgpu NDC).
pub fn perspective_rh(fov_y_radians: f32, aspect_ratio: f32, z_near: f32, z_far: f32) -> glam::Mat4 {
    let f = 1.0 / (0.5 * fov_y_radians).tan();
    let r = z_far / (z_near - z_far);
    glam::Mat4::from_cols(
        glam::Vec4::new(f / aspect_ratio.max(1e-4), 0.0, 0.0, 0.0),
        glam::Vec4::new(0.0, f, 0.0, 0.0),
        glam::Vec4::new(0.0, 0.0, r, -1.0),
        glam::Vec4::new(0.0, 0.0, r * z_near, 0.0),
    )
}

/// Right-handed view matrix looking from `eye` towards `center` with `up`.
pub fn look_at_rh(eye: glam::Vec3, center: glam::Vec3, up: glam::Vec3) -> glam::Mat4 {
    let f = (center - eye).normalize_or_zero();
    let s = f.cross(up).normalize_or_zero();
    let u = s.cross(f);
    glam::Mat4::from_cols(
        glam::Vec4::new(s.x, u.x, -f.x, 0.0),
        glam::Vec4::new(s.y, u.y, -f.y, 0.0),
        glam::Vec4::new(s.z, u.z, -f.z, 0.0),
        glam::Vec4::new(-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0),
    )
}

/// Apply sub-pixel jitter directly to a column-major right-handed projection matrix.
pub fn apply_jitter(mut proj: glam::Mat4, jx_ndc: f32, jy_ndc: f32) -> glam::Mat4 {
    proj.z_axis.x += jx_ndc;
    proj.z_axis.y += jy_ndc;
    proj
}

/// Build an orthonormal rotation matrix/quat aligning local +Y with `dir`.
pub fn quat_from_up(dir: glam::Vec3) -> glam::Quat {
    let d = dir.normalize_or_zero();
    if d.length_squared() < 1e-6 {
        return glam::Quat::IDENTITY;
    }
    glam::Quat::from_rotation_arc(glam::Vec3::Y, d)
}

/// Smoothstep helper matching WGSL semantics.
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Simple deterministic hash for procedural placement (stars, asteroids, terrain).
pub fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

pub fn hash_f32(seed: u32) -> f32 {
    (hash_u32(seed) as f32) / (u32::MAX as f32)
}

pub fn hash_range(seed: u32, min: f32, max: f32) -> f32 {
    min + (max - min) * hash_f32(seed)
}

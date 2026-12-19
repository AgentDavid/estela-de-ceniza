use bytemuck::{Pod, Zeroable};

/// Vertex format for ships, megastructures, terrain, resources and pilot mesh.
/// Total size: 56 bytes (packed tightly in vertex buffers).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub albedo: [f32; 3],
    /// x = metallic [0..1], y = roughness [0.04..1], z = emissive_strength [0..10+]
    pub pbr: [f32; 3],
    pub uv: [f32; 2],
}

impl Vertex {
    pub const ATTRIBS: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x3,
        2 => Float32x3,
        3 => Float32x3,
        4 => Float32x2,
    ];

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRIBS,
        }
    }
}

/// Ray tracing quality level selectable at runtime (F2 or TAB menu).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RtQuality {
    Off = 0,
    Medium = 1,
    Ultra = 2,
}

impl RtQuality {
    pub fn label(self) -> &'static str {
        match self {
            RtQuality::Off => "Off",
            RtQuality::Medium => "Medio",
            RtQuality::Ultra => "Ultra RTX",
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            RtQuality::Off => RtQuality::Medium,
            RtQuality::Medium => RtQuality::Ultra,
            RtQuality::Ultra => RtQuality::Off,
        }
    }
}

/// Per-frame GPU uniform buffer.
/// STRICTLY 16-byte aligned fields (no vec3) so Rust & WGSL layouts match byte-for-byte.
/// Size: 4 * 64 + 8 * 16 = 384 bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct FrameUniforms {
    pub view_proj: [[f32; 4]; 4],
    pub prev_view_proj: [[f32; 4]; 4],
    pub inv_view_proj: [[f32; 4]; 4],
    pub view: [[f32; 4]; 4],
    /// xyz = camera world pos, w = elapsed time (seconds)
    pub camera_pos_time: [f32; 4],
    /// xyz = normalized direction TOWARDS sun, w = sun angular radius
    pub sun_dir_radius: [f32; 4],
    /// x = internal_w, y = internal_h, z = display_w, w = display_h
    pub resolution: [f32; 4],
    /// x = jitter_x (NDC), y = jitter_y (NDC), z = prev_jitter_x, w = prev_jitter_y
    pub jitter: [f32; 4],
    /// x = rt_quality (0/1/2), y = rt_primitive_count, z = frame_index, w = exposure
    pub rt_params: [f32; 4],
    /// x = cloud_base_y, y = cloud_top_y, z = space_blend [0..1], w = is_sky_pass
    pub atmosphere: [f32; 4],
    /// xyz = nebula primary tint, w = ring_planet_elevation
    pub sky_tint: [f32; 4],
    /// x = near, y = far, z = sharpness, w = boost_warp [0..1]
    pub post_params: [f32; 4],
}

/// Per-draw model uniform buffer (using dynamic offset or dedicated push buffer).
/// Size: 2 * 64 + 2 * 16 = 160 bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct ModelUniforms {
    pub model: [[f32; 4]; 4],
    pub prev_model: [[f32; 4]; 4],
    /// xyz = emissive tint override / thruster boost color, w = emissive multiplier
    pub emissive_override: [f32; 4],
    /// x = panel_scale (procedural hull seam frequency), y = wear_amount [0..1], z = object_id, w = flags (1.0 = unlit/emissive VFX)
    pub material_params: [f32; 4],
}

/// GPU Ray-Tracing analytic volume primitive stored in storage buffer.
/// kind: 0 = Sphere, 1 = OBB (oriented box), 2 = Cylinder (Y-axis in local space)
/// Size: 6 * 16 = 96 bytes (matches WGSL `RtPrimitive` exactly).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct RtPrimitive {
    /// xyz = world center, w = kind (0.0 sphere, 1.0 box, 2.0 cylinder)
    pub center_kind: [f32; 4],
    /// xyz = half extents (for sphere, x = radius), w = bounding radius for fast sphere cull
    pub half_extents_bound: [f32; 4],
    /// quaternion xyzw (local -> world)
    pub rotation: [f32; 4],
    /// xyz = linear albedo, w = metallic
    pub albedo_metallic: [f32; 4],
    /// xyz = linear emissive rgb, w = roughness
    pub emissive_roughness: [f32; 4],
    /// x = self_ignore_id (matching ModelUniforms.material_params.z), y = opacity, z/w = reserved
    pub meta: [f32; 4],
}

impl RtPrimitive {
    pub fn sphere(
        center: glam::Vec3,
        radius: f32,
        albedo: [f32; 3],
        metallic: f32,
        roughness: f32,
        emissive: [f32; 3],
        object_id: f32,
    ) -> Self {
        Self {
            center_kind: [center.x, center.y, center.z, 0.0],
            half_extents_bound: [radius, radius, radius, radius],
            rotation: [0.0, 0.0, 0.0, 1.0],
            albedo_metallic: [albedo[0], albedo[1], albedo[2], metallic],
            emissive_roughness: [emissive[0], emissive[1], emissive[2], roughness],
            meta: [object_id, 1.0, 0.0, 0.0],
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn obb(
        center: glam::Vec3,
        half_extents: glam::Vec3,
        rotation: glam::Quat,
        albedo: [f32; 3],
        metallic: f32,
        roughness: f32,
        emissive: [f32; 3],
        object_id: f32,
    ) -> Self {
        let q = rotation.normalize();
        let bound = half_extents.length();
        Self {
            center_kind: [center.x, center.y, center.z, 1.0],
            half_extents_bound: [half_extents.x, half_extents.y, half_extents.z, bound],
            rotation: [q.x, q.y, q.z, q.w],
            albedo_metallic: [albedo[0], albedo[1], albedo[2], metallic],
            emissive_roughness: [emissive[0], emissive[1], emissive[2], roughness],
            meta: [object_id, 1.0, 0.0, 0.0],
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn cylinder(
        center: glam::Vec3,
        radius: f32,
        half_height: f32,
        rotation: glam::Quat,
        albedo: [f32; 3],
        metallic: f32,
        roughness: f32,
        emissive: [f32; 3],
        object_id: f32,
    ) -> Self {
        let q = rotation.normalize();
        let bound = (radius * radius + half_height * half_height).sqrt();
        Self {
            center_kind: [center.x, center.y, center.z, 2.0],
            half_extents_bound: [radius, half_height, radius, bound],
            rotation: [q.x, q.y, q.z, q.w],
            albedo_metallic: [albedo[0], albedo[1], albedo[2], metallic],
            emissive_roughness: [emissive[0], emissive[1], emissive[2], roughness],
            meta: [object_id, 1.0, 0.0, 0.0],
        }
    }
}

/// Uniform buffer for the TSR / DLSS-compatible temporal upscaling pass.
/// Size: 4 * 16 = 64 bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct UpscaleUniforms {
    /// x = internal_w, y = internal_h, z = display_w, w = display_h
    pub resolution: [f32; 4],
    /// x = jitter_x (in internal pixels), y = jitter_y, z = history_valid (0/1), w = sharpen [0..1]
    pub params: [f32; 4],
    /// x = blend_alpha, y = motion_scale, z = frame_index, w = mode_id
    pub tuning: [f32; 4],
    pub _pad: [f32; 4],
}

/// Uniform buffer for HDR Bloom + ACES Filmic tonemapping pass.
/// Size: 2 * 16 = 32 bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct PostUniforms {
    /// x = display_w, y = display_h, z = exposure, w = bloom_intensity
    pub params: [f32; 4],
    /// x = vignette_strength, y = boost_warp [0..1], z = chromatic_aberration, w = time
    pub fx: [f32; 4],
}

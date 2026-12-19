pub mod dlss_bridge;
pub mod gpu_context;
pub mod types;
pub mod upscaler;

use crate::render::dlss_bridge::DlssBridge;
use crate::render::gpu_context::GpuContext;
use crate::render::types::{
    FrameUniforms, ModelUniforms, PostUniforms, RtPrimitive, RtQuality, UpscaleUniforms, Vertex,
};
use crate::render::upscaler::UpscaleMode;
use bytemuck::Zeroable;
use wgpu::util::DeviceExt;

pub const MAX_RT_PRIMITIVES: usize = 320;
const MAX_DRAW_CALLS: usize = 512;

pub struct GpuMesh {
    pub vertex_buffer: wgpu::Buffer,
    pub index_buffer: wgpu::Buffer,
    pub index_count: u32,
}

impl GpuMesh {
    pub fn upload(device: &wgpu::Device, label: &str, verts: &[Vertex], indices: &[u32]) -> Self {
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(&format!("{label}_vb")),
            contents: bytemuck::cast_slice(verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(&format!("{label}_ib")),
            contents: bytemuck::cast_slice(indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        Self {
            vertex_buffer,
            index_buffer,
            index_count: indices.len() as u32,
        }
    }
}

pub struct DrawCmd<'a> {
    pub mesh: &'a GpuMesh,
    pub model: ModelUniforms,
    pub additive_vfx: bool,
}

struct RenderTargets {
    internal_w: u32,
    internal_h: u32,
    display_w: u32,
    display_h: u32,
    hdr_color: wgpu::TextureView,
    velocity_depth: wgpu::TextureView,
    depth: wgpu::TextureView,
    history_views: [wgpu::TextureView; 2],
    _textures: Vec<wgpu::Texture>,
}

impl RenderTargets {
    fn create(
        device: &wgpu::Device,
        display_w: u32,
        display_h: u32,
        mode: UpscaleMode,
    ) -> Self {
        let display_w = display_w.max(64);
        let display_h = display_h.max(64);
        let (internal_w, internal_h) = mode.internal_size(display_w, display_h);

        let make_tex = |label: &str, w: u32, h: u32, format: wgpu::TextureFormat, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };

        let rt_usage =
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let hdr_tex = make_tex(
            "hdr_color",
            internal_w,
            internal_h,
            wgpu::TextureFormat::Rgba16Float,
            rt_usage,
        );
        let vel_tex = make_tex(
            "velocity_depth",
            internal_w,
            internal_h,
            wgpu::TextureFormat::Rgba16Float,
            rt_usage,
        );
        let depth_tex = make_tex(
            "scene_depth",
            internal_w,
            internal_h,
            wgpu::TextureFormat::Depth32Float,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let hist0 = make_tex(
            "tsr_history_0",
            display_w,
            display_h,
            wgpu::TextureFormat::Rgba16Float,
            rt_usage,
        );
        let hist1 = make_tex(
            "tsr_history_1",
            display_w,
            display_h,
            wgpu::TextureFormat::Rgba16Float,
            rt_usage,
        );

        let hdr_color = hdr_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let velocity_depth = vel_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let depth = depth_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let history_views = [
            hist0.create_view(&wgpu::TextureViewDescriptor::default()),
            hist1.create_view(&wgpu::TextureViewDescriptor::default()),
        ];

        Self {
            internal_w,
            internal_h,
            display_w,
            display_h,
            hdr_color,
            velocity_depth,
            depth,
            history_views,
            _textures: vec![hdr_tex, vel_tex, depth_tex, hist0, hist1],
        }
    }
}

pub struct Renderer {
    pub gpu: GpuContext,
    pub dlss: DlssBridge,
    pub rt_quality: RtQuality,
    pub upscale_mode: UpscaleMode,

    targets: RenderTargets,
    history_idx: usize,
    history_valid: bool,
    pub frame_index: u32,

    frame_ub: wgpu::Buffer,
    rt_prims_sb: wgpu::Buffer,
    model_ub: wgpu::Buffer,
    model_stride: u32,
    upscale_ub: wgpu::Buffer,
    post_ub: wgpu::Buffer,
    linear_sampler: wgpu::Sampler,

    frame_bg: wgpu::BindGroup,
    model_bg: wgpu::BindGroup,
    tsr_bgl: wgpu::BindGroupLayout,
    tsr_bgs: [wgpu::BindGroup; 2],
    post_bgl: wgpu::BindGroupLayout,
    post_bgs: [wgpu::BindGroup; 2],

    sky_pipeline: wgpu::RenderPipeline,
    scene_pipeline: wgpu::RenderPipeline,
    vfx_pipeline: wgpu::RenderPipeline,
    tsr_pipeline: wgpu::RenderPipeline,
    post_pipeline: wgpu::RenderPipeline,

    pub egui_renderer: egui_wgpu::Renderer,
}

impl Renderer {
    pub fn new(window: std::sync::Arc<winit::window::Window>) -> Result<Self, String> {
        let gpu = GpuContext::new(window)?;
        let dlss = DlssBridge::probe(&gpu.adapter_name);

        // On discrete RTX (e.g. RTX 3060 Mobile) default to Ultra RTX + DLSS/TSR Quality 67%.
        let rt_quality = if gpu.is_discrete_rtx {
            RtQuality::Ultra
        } else {
            RtQuality::Medium
        };
        let upscale_mode = UpscaleMode::Quality;

        let device = &gpu.device;
        let display_w = gpu.surface_config.width;
        let display_h = gpu.surface_config.height;
        let targets = RenderTargets::create(device, display_w, display_h, upscale_mode);

        let linear_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear_clamp"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        let align = device.limits().min_uniform_buffer_offset_alignment.max(256);
        let raw_model_size = std::mem::size_of::<ModelUniforms>() as u32;
        let model_stride = raw_model_size.div_ceil(align) * align;

        let frame_ub = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("frame_uniforms"),
            contents: bytemuck::bytes_of(&FrameUniforms::zeroed()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let init_prims = vec![RtPrimitive::zeroed(); MAX_RT_PRIMITIVES];
        let rt_prims_sb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("rt_primitives"),
            contents: bytemuck::cast_slice(&init_prims),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        });
        let model_ub = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("model_uniforms_ring"),
            size: (model_stride as u64) * (MAX_DRAW_CALLS as u64),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let upscale_ub = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("upscale_uniforms"),
            contents: bytemuck::bytes_of(&UpscaleUniforms::zeroed()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let post_ub = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("post_uniforms"),
            contents: bytemuck::bytes_of(&PostUniforms::zeroed()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let frame_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let model_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("model_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(
                        std::mem::size_of::<ModelUniforms>() as u64
                    ),
                },
                count: None,
            }],
        });

        let frame_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame_bg"),
            layout: &frame_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: frame_ub.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: rt_prims_sb.as_entire_binding(),
                },
            ],
        });
        let model_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("model_bg"),
            layout: &model_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &model_ub,
                    offset: 0,
                    size: wgpu::BufferSize::new(std::mem::size_of::<ModelUniforms>() as u64),
                }),
            }],
        });

        let tsr_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tsr_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let post_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let tsr_bgs =
            Self::make_tsr_bgs(device, &tsr_bgl, &upscale_ub, &targets, &linear_sampler);
        let post_bgs = Self::make_post_bgs(device, &post_bgl, &post_ub, &targets, &linear_sampler);

        // Compile WGSL modules
        let scene_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene_rt.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/scene_rt.wgsl").into()),
        });
        let tsr_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("tsr_upscale.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/tsr_upscale.wgsl").into()),
        });
        let post_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("tonemap_bloom.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/tonemap_bloom.wgsl").into()),
        });

        let scene_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene_pl"),
            bind_group_layouts: &[Some(&frame_bgl), Some(&model_bgl)],
            immediate_size: 0,
        });
        let mrt_targets = [
            Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba16Float,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            }),
            Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba16Float,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            }),
        ];

        let sky_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky_pipeline"),
            layout: Some(&scene_pl),
            vertex: wgpu::VertexState {
                module: &scene_mod,
                entry_point: Some("vs_sky"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &scene_mod,
                entry_point: Some("fs_sky"),
                compilation_options: Default::default(),
                targets: &mrt_targets,
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });

        let scene_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("scene_pipeline"),
            layout: Some(&scene_pl),
            vertex: wgpu::VertexState {
                module: &scene_mod,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(Vertex::desc())],
            },
            fragment: Some(wgpu::FragmentState {
                module: &scene_mod,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &mrt_targets,
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });

        let additive_targets = [
            Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba16Float,
                blend: Some(wgpu::BlendState {
                    color: wgpu::BlendComponent {
                        src_factor: wgpu::BlendFactor::One,
                        dst_factor: wgpu::BlendFactor::One,
                        operation: wgpu::BlendOperation::Add,
                    },
                    alpha: wgpu::BlendComponent::OVER,
                }),
                write_mask: wgpu::ColorWrites::ALL,
            }),
            Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba16Float,
                blend: None,
                write_mask: wgpu::ColorWrites::empty(),
            }),
        ];

        let vfx_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("vfx_pipeline"),
            layout: Some(&scene_pl),
            vertex: wgpu::VertexState {
                module: &scene_mod,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(Vertex::desc())],
            },
            fragment: Some(wgpu::FragmentState {
                module: &scene_mod,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &additive_targets,
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });

        let tsr_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("tsr_pl"),
            bind_group_layouts: &[Some(&tsr_bgl)],
            immediate_size: 0,
        });
        let tsr_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("tsr_pipeline"),
            layout: Some(&tsr_pl),
            vertex: wgpu::VertexState {
                module: &tsr_mod,
                entry_point: Some("vs_fullscreen"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &tsr_mod,
                entry_point: Some("fs_tsr"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba16Float,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });

        let post_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("post_pl"),
            bind_group_layouts: &[Some(&post_bgl)],
            immediate_size: 0,
        });
        let post_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("post_pipeline"),
            layout: Some(&post_pl),
            vertex: wgpu::VertexState {
                module: &post_mod,
                entry_point: Some("vs_fullscreen"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &post_mod,
                entry_point: Some("fs_tonemap"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: gpu.surface_config.format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });

        let egui_renderer = egui_wgpu::Renderer::new(
            device,
            gpu.surface_config.format,
            egui_wgpu::RendererOptions {
                msaa_samples: 1,
                depth_stencil_format: None,
                dithering: true,
                predictable_texture_filtering: false,
            },
        );

        Ok(Self {
            gpu,
            dlss,
            rt_quality,
            upscale_mode,
            targets,
            history_idx: 0,
            history_valid: false,
            frame_index: 0,
            frame_ub,
            rt_prims_sb,
            model_ub,
            model_stride,
            upscale_ub,
            post_ub,
            linear_sampler,
            frame_bg,
            model_bg,
            tsr_bgl,
            tsr_bgs,
            post_bgl,
            post_bgs,
            sky_pipeline,
            scene_pipeline,
            vfx_pipeline,
            tsr_pipeline,
            post_pipeline,
            egui_renderer,
        })
    }

    fn make_tsr_bgs(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        upscale_ub: &wgpu::Buffer,
        t: &RenderTargets,
        samp: &wgpu::Sampler,
    ) -> [wgpu::BindGroup; 2] {
        let make = |idx: usize, hist_idx: usize| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("tsr_bg_{idx}")),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: upscale_ub.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&t.hdr_color),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&t.velocity_depth),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(&t.history_views[hist_idx]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::Sampler(samp),
                    },
                ],
            })
        };
        [make(0, 1), make(1, 0)]
    }

    fn make_post_bgs(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        post_ub: &wgpu::Buffer,
        t: &RenderTargets,
        samp: &wgpu::Sampler,
    ) -> [wgpu::BindGroup; 2] {
        let make = |idx: usize| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("post_bg_{idx}")),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: post_ub.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&t.history_views[idx]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(samp),
                    },
                ],
            })
        };
        [make(0), make(1)]
    }

    pub fn internal_size(&self) -> (u32, u32) {
        (self.targets.internal_w, self.targets.internal_h)
    }

    pub fn display_size(&self) -> (u32, u32) {
        (self.targets.display_w, self.targets.display_h)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.gpu.resize(width, height);
        self.rebuild_targets();
    }

    pub fn set_upscale_mode(&mut self, mode: UpscaleMode) {
        if mode != self.upscale_mode {
            self.upscale_mode = mode;
            self.rebuild_targets();
        }
    }

    fn rebuild_targets(&mut self) {
        let dw = self.gpu.surface_config.width.max(64);
        let dh = self.gpu.surface_config.height.max(64);
        self.targets = RenderTargets::create(&self.gpu.device, dw, dh, self.upscale_mode);
        self.tsr_bgs = Self::make_tsr_bgs(
            &self.gpu.device,
            &self.tsr_bgl,
            &self.upscale_ub,
            &self.targets,
            &self.linear_sampler,
        );
        self.post_bgs = Self::make_post_bgs(
            &self.gpu.device,
            &self.post_bgl,
            &self.post_ub,
            &self.targets,
            &self.linear_sampler,
        );
        self.history_valid = false;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_frame(
        &mut self,
        frame_uniforms: &FrameUniforms,
        rt_prims: &[RtPrimitive],
        draws: &[DrawCmd<'_>],
        jitter_px: (f32, f32),
        boost_warp: f32,
        elapsed_time: f32,
        egui_ctx: &egui::Context,
        egui_output: egui::FullOutput,
        screen_desc: egui_wgpu::ScreenDescriptor,
    ) -> Result<(), String> {
        let surface_tex = match self.gpu.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(tex)
            | wgpu::CurrentSurfaceTexture::Suboptimal(tex) => tex,
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.gpu
                    .surface
                    .configure(&self.gpu.device, &self.gpu.surface_config);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                self.gpu
                    .surface
                    .configure(&self.gpu.device, &self.gpu.surface_config);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(());
            }
            other => return Err(format!("Surface texture unavailable: {other:?}")),
        };
        let surface_view = surface_tex
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let queue = &self.gpu.queue;
        let device = &self.gpu.device;

        queue.write_buffer(&self.frame_ub, 0, bytemuck::bytes_of(frame_uniforms));
        let prim_count = rt_prims.len().min(MAX_RT_PRIMITIVES);
        if prim_count > 0 {
            queue.write_buffer(
                &self.rt_prims_sb,
                0,
                bytemuck::cast_slice(&rt_prims[..prim_count]),
            );
        }

        let draw_count = draws.len().min(MAX_DRAW_CALLS);
        for (i, d) in draws[..draw_count].iter().enumerate() {
            let offset = (i as u64) * (self.model_stride as u64);
            queue.write_buffer(&self.model_ub, offset, bytemuck::bytes_of(&d.model));
        }

        let ups_u = UpscaleUniforms {
            resolution: [
                self.targets.internal_w as f32,
                self.targets.internal_h as f32,
                self.targets.display_w as f32,
                self.targets.display_h as f32,
            ],
            params: [
                jitter_px.0,
                jitter_px.1,
                if self.history_valid { 1.0 } else { 0.0 },
                self.upscale_mode.sharpen(),
            ],
            tuning: [
                0.14,
                1.0,
                self.frame_index as f32,
                self.upscale_mode as u32 as f32,
            ],
            _pad: [0.0; 4],
        };
        queue.write_buffer(&self.upscale_ub, 0, bytemuck::bytes_of(&ups_u));

        let post_u = PostUniforms {
            params: [
                self.targets.display_w as f32,
                self.targets.display_h as f32,
                frame_uniforms.rt_params[3],
                0.28,
            ],
            fx: [0.18, boost_warp, 0.0012, elapsed_time],
        };
        queue.write_buffer(&self.post_ub, 0, bytemuck::bytes_of(&post_u));

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("main_frame_encoder"),
        });

        // 1. Scene + Sky MRT Pass (internal resolution)
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene_rt_pass"),
                color_attachments: &[
                    Some(wgpu::RenderPassColorAttachment {
                        view: &self.targets.hdr_color,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                    Some(wgpu::RenderPassColorAttachment {
                        view: &self.targets.velocity_depth,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color {
                                r: 0.0,
                                g: 0.0,
                                b: 9999.0,
                                a: 0.0,
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                ],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.targets.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            // Sky backdrop first (draws at far depth)
            pass.set_pipeline(&self.sky_pipeline);
            pass.set_bind_group(0, &self.frame_bg, &[]);
            pass.set_bind_group(1, &self.model_bg, &[0]);
            pass.draw(0..3, 0..1);

            // Opaque geometry
            pass.set_pipeline(&self.scene_pipeline);
            for (i, d) in draws[..draw_count].iter().enumerate() {
                if d.additive_vfx {
                    continue;
                }
                let dyn_off = (i as u32) * self.model_stride;
                pass.set_bind_group(1, &self.model_bg, &[dyn_off]);
                pass.set_vertex_buffer(0, d.mesh.vertex_buffer.slice(..));
                pass.set_index_buffer(d.mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..d.mesh.index_count, 0, 0..1);
            }

            // Additive VFX geometry (thrusters, mining beam, boost rings)
            pass.set_pipeline(&self.vfx_pipeline);
            for (i, d) in draws[..draw_count].iter().enumerate() {
                if !d.additive_vfx {
                    continue;
                }
                let dyn_off = (i as u32) * self.model_stride;
                pass.set_bind_group(1, &self.model_bg, &[dyn_off]);
                pass.set_vertex_buffer(0, d.mesh.vertex_buffer.slice(..));
                pass.set_index_buffer(d.mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..d.mesh.index_count, 0, 0..1);
            }
        }

        // 2. TSR / DLSS-compatible Temporal Super-Resolution Pass (writes into history_views[write_idx])
        let write_idx = self.history_idx;
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("tsr_upscale_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.targets.history_views[write_idx],
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.tsr_pipeline);
            pass.set_bind_group(0, &self.tsr_bgs[write_idx], &[]);
            pass.draw(0..3, 0..1);
        }

        // 3. HDR Bloom + ACES Filmic Tonemapping -> Swapchain
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("tonemap_bloom_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &surface_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.post_pipeline);
            pass.set_bind_group(0, &self.post_bgs[write_idx], &[]);
            pass.draw(0..3, 0..1);
        }

        // 4. Minimalist egui Overlay Pass
        let tris = egui_ctx.tessellate(egui_output.shapes, egui_output.pixels_per_point);
        for (id, deltas) in &egui_output.textures_delta.set {
            for delta in deltas {
                self.egui_renderer.update_texture(device, queue, *id, delta);
            }
        }
        let user_cmds =
            self.egui_renderer
                .update_buffers(device, queue, &mut encoder, &tris, &screen_desc);
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("egui_overlay_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &surface_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let mut pass = pass.forget_lifetime();
            self.egui_renderer.render(&mut pass, &tris, &screen_desc);
        }
        for id in &egui_output.textures_delta.free {
            self.egui_renderer.free_texture(id);
        }

        let mut all_cmds = user_cmds;
        all_cmds.push(encoder.finish());
        queue.submit(all_cmds);
        queue.present(surface_tex);

        self.history_idx = 1 - self.history_idx;
        self.history_valid = true;
        self.frame_index = self.frame_index.wrapping_add(1);
        Ok(())
    }
}

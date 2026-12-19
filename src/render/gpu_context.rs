//! High-performance GPU context initialization specifically tuned for
//! Windows 11 + NVIDIA GeForce RTX 3060 Mobile (while remaining Vulkan-ready for Android).

pub struct GpuContext {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub adapter_name: String,
    pub backend_name: String,
    pub device_type_name: String,
    pub is_discrete_rtx: bool,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub surface: wgpu::Surface<'static>,
    pub surface_config: wgpu::SurfaceConfiguration,
    pub vsync: bool,
}

fn score_adapter(info: &wgpu::AdapterInfo) -> i32 {
    let mut score = 0;
    match info.device_type {
        wgpu::DeviceType::DiscreteGpu => score += 1000,
        wgpu::DeviceType::IntegratedGpu => score += 200,
        wgpu::DeviceType::VirtualGpu => score += 100,
        wgpu::DeviceType::Cpu => score += 10,
        wgpu::DeviceType::Other => score += 50,
    }
    let name_lower = info.name.to_lowercase();
    if name_lower.contains("nvidia") || name_lower.contains("rtx") || name_lower.contains("geforce")
    {
        score += 500;
    } else if name_lower.contains("radeon rx") || name_lower.contains("amd") {
        score += 250;
    }
    match info.backend {
        wgpu::Backend::Vulkan => score += 200,
        wgpu::Backend::Dx12 => score += 180,
        wgpu::Backend::Metal => score += 180,
        _ => score += 20,
    }
    score
}

impl GpuContext {
    pub fn new(window: std::sync::Arc<winit::window::Window>) -> Result<Self, String> {
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);

        let backends = wgpu::Backends::from_env()
            .unwrap_or(wgpu::Backends::VULKAN | wgpu::Backends::DX12 | wgpu::Backends::METAL);

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });

        let surface = instance
            .create_surface(window)
            .map_err(|e| format!("Error creando superficie grafica: {e}"))?;

        let adapter = pollster::block_on(async {
            let candidates = instance.enumerate_adapters(backends).await;
            let mut best: Option<(i32, wgpu::Adapter)> = None;
            for cand in candidates {
                if !cand.is_surface_supported(&surface) {
                    continue;
                }
                let info = cand.get_info();
                let sc = score_adapter(&info);
                log::info!(
                    "Adaptador detectado: '{}' ({:?}, {:?}) score={}",
                    info.name,
                    info.device_type,
                    info.backend,
                    sc
                );
                if best.as_ref().map(|(s, _)| sc > *s).unwrap_or(true) {
                    best = Some((sc, cand));
                }
            }
            if let Some((_, a)) = best {
                Ok(a)
            } else {
                instance
                    .request_adapter(&wgpu::RequestAdapterOptions {
                        power_preference: wgpu::PowerPreference::HighPerformance,
                        compatible_surface: Some(&surface),
                        force_fallback_adapter: false,
                        apply_limit_buckets: false,
                    })
                    .await
                    .map_err(|e| format!("No se encontro una GPU compatible: {e}"))
            }
        })?;

        let info = adapter.get_info();
        let adapter_name = info.name.clone();
        let backend_name = format!("{:?}", info.backend);
        let device_type_name = format!("{:?}", info.device_type);
        let name_lower = adapter_name.to_lowercase();
        let is_discrete_rtx = info.device_type == wgpu::DeviceType::DiscreteGpu
            && (name_lower.contains("rtx") || name_lower.contains("nvidia"));

        log::info!(
            "GPU seleccionada: {} | Backend: {} | Tipo: {}",
            adapter_name,
            backend_name,
            device_type_name
        );

        let limits = wgpu::Limits::default().using_resolution(adapter.limits());
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("EstelaDeCenizaDevice"),
            required_features: wgpu::Features::empty(),
            required_limits: limits,
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .map_err(|e| format!("Error creando wgpu::Device: {e}"))?;

        let caps = surface.get_capabilities(&adapter);
        // egui-wgpu prefers non-sRGB Bgra8Unorm/Rgba8Unorm when our tonemap pass handles sRGB encoding manually.
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| {
                matches!(
                    f,
                    wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm
                )
            })
            .unwrap_or_else(|| caps.formats[0]);

        let present_mode = pick_present_mode(&caps.present_modes, false);
        let alpha_mode = caps.alpha_modes[0];

        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width,
            height,
            present_mode,
            alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&device, &surface_config);

        Ok(Self {
            instance,
            adapter,
            adapter_name,
            backend_name,
            device_type_name,
            is_discrete_rtx,
            device,
            queue,
            surface,
            surface_config,
            vsync: false,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.surface_config.width = width;
        self.surface_config.height = height;
        self.surface.configure(&self.device, &self.surface_config);
    }

    pub fn toggle_vsync(&mut self) {
        self.vsync = !self.vsync;
        let caps = self.surface.get_capabilities(&self.adapter);
        self.surface_config.present_mode = pick_present_mode(&caps.present_modes, self.vsync);
        self.surface.configure(&self.device, &self.surface_config);
    }
}

fn pick_present_mode(available: &[wgpu::PresentMode], vsync: bool) -> wgpu::PresentMode {
    if vsync {
        if available.contains(&wgpu::PresentMode::Fifo) {
            return wgpu::PresentMode::Fifo;
        }
        return wgpu::PresentMode::AutoVsync;
    }
    if available.contains(&wgpu::PresentMode::Mailbox) {
        wgpu::PresentMode::Mailbox
    } else if available.contains(&wgpu::PresentMode::Immediate) {
        wgpu::PresentMode::Immediate
    } else if available.contains(&wgpu::PresentMode::AutoNoVsync) {
        wgpu::PresentMode::AutoNoVsync
    } else {
        wgpu::PresentMode::Fifo
    }
}

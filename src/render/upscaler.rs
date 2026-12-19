/// Temporal Super-Resolution / DLSS quality presets matching NVIDIA DLSS scale ratios.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpscaleMode {
    NativeTaa = 0,
    Quality = 1,
    Balanced = 2,
    Performance = 3,
    UltraPerformance = 4,
}

impl UpscaleMode {
    pub const ALL: [UpscaleMode; 5] = [
        UpscaleMode::NativeTaa,
        UpscaleMode::Quality,
        UpscaleMode::Balanced,
        UpscaleMode::Performance,
        UpscaleMode::UltraPerformance,
    ];

    pub fn scale_factor(self) -> f32 {
        match self {
            UpscaleMode::NativeTaa => 1.00,
            UpscaleMode::Quality => 0.67,
            UpscaleMode::Balanced => 0.58,
            UpscaleMode::Performance => 0.50,
            UpscaleMode::UltraPerformance => 0.33,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            UpscaleMode::NativeTaa => "Nativo 100%",
            UpscaleMode::Quality => "Calidad 67%",
            UpscaleMode::Balanced => "Equilibrado 58%",
            UpscaleMode::Performance => "Rendimiento 50%",
            UpscaleMode::UltraPerformance => "Ultra Perf 33%",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            UpscaleMode::NativeTaa => "100%",
            UpscaleMode::Quality => "Calidad 67%",
            UpscaleMode::Balanced => "Eq. 58%",
            UpscaleMode::Performance => "Perf 50%",
            UpscaleMode::UltraPerformance => "Ultra 33%",
        }
    }

    pub fn sharpen(self) -> f32 {
        match self {
            UpscaleMode::NativeTaa => 0.15,
            UpscaleMode::Quality => 0.32,
            UpscaleMode::Balanced => 0.42,
            UpscaleMode::Performance => 0.52,
            UpscaleMode::UltraPerformance => 0.62,
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            UpscaleMode::NativeTaa => UpscaleMode::Quality,
            UpscaleMode::Quality => UpscaleMode::Balanced,
            UpscaleMode::Balanced => UpscaleMode::Performance,
            UpscaleMode::Performance => UpscaleMode::UltraPerformance,
            UpscaleMode::UltraPerformance => UpscaleMode::NativeTaa,
        }
    }

    /// Compute internal rendering resolution for a given display resolution.
    pub fn internal_size(self, display_w: u32, display_h: u32) -> (u32, u32) {
        let s = self.scale_factor();
        let w = ((display_w.max(1) as f32) * s).round().max(64.0) as u32;
        let h = ((display_h.max(1) as f32) * s).round().max(64.0) as u32;
        (w.min(display_w.max(64)), h.min(display_h.max(64)))
    }
}

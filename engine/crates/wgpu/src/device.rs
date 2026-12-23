// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use temperline_gpu::EngineError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdapterKind {
    Metal,
    WebGpu,
    WebGl,
    Other,
}

impl AdapterKind {
    fn of(backend: wgpu::Backend) -> Self {
        match backend {
            wgpu::Backend::Metal => Self::Metal,
            wgpu::Backend::BrowserWebGpu => Self::WebGpu,
            wgpu::Backend::Gl => Self::WebGl,
            _ => Self::Other,
        }
    }
}

pub(crate) struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub name: String,
    pub kind: AdapterKind,
    failed: Arc<AtomicBool>,
}

impl Gpu {
    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        let info = device.adapter_info();
        let failed = Arc::new(AtomicBool::new(false));
        let errors = Arc::clone(&failed);
        device.on_uncaptured_error(Arc::new(move |_| errors.store(true, Ordering::Release)));
        let lost = Arc::clone(&failed);
        device.set_device_lost_callback(move |_, _| lost.store(true, Ordering::Release));
        Self {
            name: info.name,
            kind: AdapterKind::of(info.backend),
            device,
            queue,
            failed,
        }
    }

    pub fn check(&self) -> Result<(), EngineError> {
        if self.failed.load(Ordering::Acquire) {
            return Err(EngineError::RenderFailed);
        }
        Ok(())
    }

    pub async fn request() -> Result<Self, EngineError> {
        let adapter = adapter().await?;
        let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_limits: limits,
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                ..Default::default()
            })
            .await
            .map_err(|_| EngineError::UnsupportedConfiguration)?;
        Ok(Self::new(device, queue))
    }
}

fn options<'a, 'b>(surface: Option<&'a wgpu::Surface<'b>>) -> wgpu::RequestAdapterOptions<'a, 'b> {
    wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: surface,
        ..Default::default()
    }
}

fn instance(backends: wgpu::Backends) -> wgpu::Instance {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = backends;
    wgpu::Instance::new(descriptor)
}

#[cfg(not(target_arch = "wasm32"))]
async fn adapter() -> Result<wgpu::Adapter, EngineError> {
    instance(wgpu::Backends::METAL)
        .request_adapter(&options(None))
        .await
        .map_err(|_| EngineError::UnsupportedConfiguration)
}

#[cfg(target_arch = "wasm32")]
async fn adapter() -> Result<wgpu::Adapter, EngineError> {
    let modern = instance(wgpu::Backends::BROWSER_WEBGPU);
    if let Ok(adapter) = modern.request_adapter(&options(None)).await {
        return Ok(adapter);
    }
    let canvas =
        web_sys::OffscreenCanvas::new(1, 1).map_err(|_| EngineError::UnsupportedConfiguration)?;
    let fallback = instance(wgpu::Backends::GL);
    let surface = fallback
        .create_surface(wgpu::SurfaceTarget::OffscreenCanvas(canvas))
        .map_err(|_| EngineError::UnsupportedConfiguration)?;
    fallback
        .request_adapter(&options(Some(&surface)))
        .await
        .map_err(|_| EngineError::UnsupportedConfiguration)
}

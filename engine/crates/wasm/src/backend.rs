// SPDX-License-Identifier: AGPL-3.0-only

use std::cell::RefCell;

use temperline_wgpu::WgpuBackend;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FilterPath {
    WebGpu,
    WebGl2,
    Cpu,
}

#[derive(Clone)]
pub(crate) struct Device {
    device: wgpu::Device,
    queue: wgpu::Queue,
    path: FilterPath,
}

impl Device {
    pub fn backend(&self) -> WgpuBackend {
        WgpuBackend::from_device(self.device.clone(), self.queue.clone())
    }
}

async fn request(path: FilterPath) -> Option<Device> {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = match path {
        FilterPath::WebGpu => wgpu::Backends::BROWSER_WEBGPU,
        FilterPath::WebGl2 => wgpu::Backends::GL,
        FilterPath::Cpu => return None,
    };
    let instance = wgpu::Instance::new(descriptor);
    let surface = match path {
        FilterPath::WebGl2 => {
            let canvas = web_sys::OffscreenCanvas::new(1, 1).ok()?;
            let target = wgpu::SurfaceTarget::OffscreenCanvas(canvas);
            Some(instance.create_surface(target).ok()?)
        }
        _ => None,
    };
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface.as_ref(),
            ..Default::default()
        })
        .await
        .ok()?;
    let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            required_limits: limits,
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        })
        .await
        .ok()?;
    Some(Device {
        device,
        queue,
        path,
    })
}

#[derive(Clone)]
pub(crate) enum Filters {
    Gpu(Device),
    Cpu,
}

thread_local! {
    static OPENED: RefCell<Vec<(Option<FilterPath>, Filters)>> = const { RefCell::new(Vec::new()) };
}

impl Filters {
    pub async fn shared(wanted: Option<FilterPath>) -> Self {
        let cached = OPENED.with_borrow(|opened| {
            opened
                .iter()
                .find(|(key, _)| *key == wanted)
                .map(|(_, filters)| filters.clone())
        });
        if let Some(filters) = cached {
            return filters;
        }
        let filters = Self::open(wanted).await;
        OPENED.with_borrow_mut(|opened| opened.push((wanted, filters.clone())));
        filters
    }

    pub fn forget() {
        OPENED.with_borrow_mut(Vec::clear);
    }

    async fn open(wanted: Option<FilterPath>) -> Self {
        let order: &[FilterPath] = match wanted {
            None => &[FilterPath::WebGpu, FilterPath::WebGl2],
            Some(FilterPath::WebGpu) => &[FilterPath::WebGpu],
            Some(FilterPath::WebGl2) => &[FilterPath::WebGl2],
            Some(FilterPath::Cpu) => &[],
        };
        for &path in order {
            if let Some(device) = request(path).await {
                return Self::Gpu(device);
            }
        }
        Self::Cpu
    }

    pub fn path(&self) -> FilterPath {
        match self {
            Self::Gpu(device) => device.path,
            Self::Cpu => FilterPath::Cpu,
        }
    }
}

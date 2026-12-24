// SPDX-License-Identifier: AGPL-3.0-only

import type { DeviceReport, FilterPath } from '~/engine/contract'
import { probeEncoders } from '~/device/encoders'
import { probeWebGl2 } from '~/device/webgl'
import { probeWebGpu } from '~/device/webgpu'

function filterPathFor(webgpu: boolean, webgl2: boolean): FilterPath {
  if (webgpu) return 'webgpu'
  return webgl2 ? 'webgl2' : 'cpu'
}

export async function detectDevice(): Promise<DeviceReport> {
  const [gpu, encoders] = await Promise.all([probeWebGpu(), probeEncoders()])
  const gl = probeWebGl2()
  return {
    userAgent: navigator.userAgent,
    cores: navigator.hardwareConcurrency,
    memoryGigabytes: (navigator as Navigator & { deviceMemory?: number }).deviceMemory ?? null,
    crossOriginIsolated: window.crossOriginIsolated,
    gpuName: gpu.adapterName ?? gl.rendererName,
    webgpu: gpu.available,
    webgl2: gl.available,
    wakeLock: 'wakeLock' in navigator,
    folderOutput: 'showDirectoryPicker' in window,
    encoders,
    filterPath: filterPathFor(gpu.available, gl.available),
  }
}

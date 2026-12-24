// SPDX-License-Identifier: AGPL-3.0-only

export interface WebGpuProbe {
  available: boolean
  adapterName: string | null
}

interface GpuAdapterInfoLike {
  vendor?: string
  architecture?: string
  device?: string
  description?: string
}

interface GpuAdapterLike {
  info?: GpuAdapterInfoLike
}

interface GpuLike {
  requestAdapter(): Promise<GpuAdapterLike | null>
}

function adapterName(info: GpuAdapterInfoLike | undefined): string | null {
  const parts = [info?.vendor, info?.architecture, info?.device, info?.description].filter(
    (part): part is string => typeof part === 'string' && part.length > 0,
  )
  return parts.length > 0 ? parts.join(' ') : null
}

export async function probeWebGpu(): Promise<WebGpuProbe> {
  const gpu = (navigator as Navigator & { gpu?: GpuLike }).gpu
  if (!gpu) return { available: false, adapterName: null }
  const adapter = await gpu.requestAdapter().catch(() => null)
  if (!adapter) return { available: false, adapterName: null }
  return { available: true, adapterName: adapterName(adapter.info) }
}

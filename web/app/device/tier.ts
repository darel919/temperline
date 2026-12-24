// SPDX-License-Identifier: AGPL-3.0-only

import type { DeviceReport } from '~/engine/contract'

export type DeviceTier = 1 | 2 | 3

export function tierOf(report: DeviceReport): DeviceTier {
  if (report.filterPath === 'webgpu') return report.userAgent.includes('Firefox/') ? 2 : 1
  return report.filterPath === 'webgl2' ? 2 : 3
}

export function tierLabel(report: DeviceReport): string {
  const tier = tierOf(report)
  if (tier === 3) return 'Tier 3 · CPU only'
  return `Tier ${tier} · ${report.filterPath === 'webgpu' ? 'WebGPU' : 'WebGL 2'}`
}

export function browserName(userAgent: string): string {
  if (userAgent.includes('Edg/')) return 'Microsoft Edge'
  if (userAgent.includes('Firefox/')) return 'Firefox'
  if (userAgent.includes('Chrome/')) return 'Chrome or Chromium'
  if (userAgent.includes('Safari/')) return 'Safari'
  return 'Unrecognised browser'
}

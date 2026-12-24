// SPDX-License-Identifier: AGPL-3.0-only

import type { DeviceReport } from '~/engine/contract'

const FNV_OFFSET = 0x811c9dc5
const FNV_PRIME = 0x01000193

export function deviceFingerprint(report: DeviceReport): string {
  const text = [report.userAgent, report.cores, report.memoryGigabytes, report.gpuName].join('|')
  let hash = FNV_OFFSET
  for (let index = 0; index < text.length; index += 1) {
    hash ^= text.charCodeAt(index)
    hash = Math.imul(hash, FNV_PRIME)
  }
  return (hash >>> 0).toString(16).padStart(8, '0')
}

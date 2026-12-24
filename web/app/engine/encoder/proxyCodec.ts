// SPDX-License-Identifier: AGPL-3.0-only

export const PROXY_CODEC = 'avc1.4d001f'

export const PROXY_BYTE_BUDGET = 64 * 1024 * 1024

const BITRATE_RANGE = { lowest: 300_000, highest: 1_500_000 }

export function proxyBitrate(durationSeconds: number): number {
  const fitting = (PROXY_BYTE_BUDGET * 8) / Math.max(durationSeconds, 1)
  return Math.round(Math.min(BITRATE_RANGE.highest, Math.max(BITRATE_RANGE.lowest, fitting)))
}

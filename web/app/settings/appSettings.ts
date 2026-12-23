// SPDX-License-Identifier: AGPL-3.0-only

import type { OutputSettings } from '~/engine/contract'
import { readStoredJson } from '~/storage/localStore'

export type OutputDestination = 'folder' | 'download'

export interface AppSettings {
  output: OutputSettings
  destination: OutputDestination
  fullQualityPreview: boolean
}

export const SETTINGS_KEY = 'temperline.settings.v1'

export const DEFAULT_APP_SETTINGS: AppSettings = {
  output: { format: 'hevc', size: '720p', detail: 'light', keepAwake: true },
  destination: 'folder',
  fullQualityPreview: false,
}

function pick<T extends string>(value: unknown, allowed: readonly T[], fallback: T): T {
  return allowed.find((option) => option === value) ?? fallback
}

function flag(value: unknown, fallback: boolean): boolean {
  return typeof value === 'boolean' ? value : fallback
}

export function parseAppSettings(value: unknown): AppSettings {
  const stored = typeof value === 'object' && value !== null ? (value as Record<string, unknown>) : {}
  const output = typeof stored.output === 'object' && stored.output !== null ? (stored.output as Record<string, unknown>) : {}
  const defaults = DEFAULT_APP_SETTINGS.output
  return {
    output: {
      format: pick(output.format, ['hevc', 'h264'], defaults.format),
      size: pick(output.size, ['720p', 'original'], defaults.size),
      detail: pick(output.detail, ['off', 'light'], defaults.detail),
      keepAwake: flag(output.keepAwake, defaults.keepAwake),
    },
    destination: pick(stored.destination, ['folder', 'download'], DEFAULT_APP_SETTINGS.destination),
    fullQualityPreview: flag(stored.fullQualityPreview, DEFAULT_APP_SETTINGS.fullQualityPreview),
  }
}

export function loadAppSettings(): AppSettings {
  return parseAppSettings(readStoredJson(SETTINGS_KEY))
}

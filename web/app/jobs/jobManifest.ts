// SPDX-License-Identifier: AGPL-3.0-only

import type { ClipSettings, OutputSettings } from '../engine/contract'

const VERSION = 1

export interface JobManifest {
  version: typeof VERSION
  engine: string
  id: string
  file: { name: string; size: number; lastModified: number }
  clip: ClipSettings
  output: OutputSettings
  outputName: string
  recordedAt: number | null
}

export function createManifest(fields: Omit<JobManifest, 'version'>): JobManifest {
  return { version: VERSION, ...fields }
}

export function parseManifest(text: string | null): JobManifest | null {
  if (text === null) return null
  try {
    const value = JSON.parse(text) as Partial<JobManifest> | null
    const complete =
      value?.version === VERSION &&
      typeof value.id === 'string' &&
      typeof value.engine === 'string' &&
      typeof value.outputName === 'string' &&
      typeof value.file?.name === 'string' &&
      typeof value.clip === 'object' &&
      typeof value.output === 'object'
    return complete ? (value as JobManifest) : null
  } catch {
    return null
  }
}

export function matchesFile(manifest: JobManifest, file: File): boolean {
  const { name, size, lastModified } = manifest.file
  return file.name === name && file.size === size && file.lastModified === lastModified
}

export function sameSettings(first: ClipSettings, second: ClipSettings): boolean {
  const keys = Object.keys(first) as (keyof ClipSettings)[]
  return keys.every((key) => JSON.stringify(first[key]) === JSON.stringify(second[key]))
}

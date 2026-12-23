// SPDX-License-Identifier: AGPL-3.0-only

import type { ClipFacts, ClipSettings, ConversionReport, OutputSettings, Progress } from '~/engine/contract'
import { outputBaseName } from '~/output/outputNames'
import type { JobManifest } from '~/jobs/jobManifest'
import { recordedAtOf } from '~/clips/recordedAt'

export type ClipStatus =
  | 'reading'
  | 'ready'
  | 'waiting'
  | 'converting'
  | 'paused'
  | 'saving'
  | 'done'
  | 'failed'
  | 'cancelled'
  | 'unreadable'

export interface ClipResult {
  report: ConversionReport
  clip: ClipSettings
  output: OutputSettings
  opfsPath: string | null
  savedName: string
}

export interface ClipItem {
  id: string
  file: File
  status: ClipStatus
  facts: ClipFacts | null
  settings: ClipSettings
  progress: Progress | null
  message: string | null
  result: ClipResult | null
  recordedAt: number | null
  job: JobManifest | null
}

export const DEFAULT_CLIP_SETTINGS: ClipSettings = {
  fieldOrder: 'auto',
  shape: 'auto',
  autoColour: true,
  amount: 1,
  brightness: 0,
  contrast: 0,
  warmth: 0,
  colour: 0,
  remaster: true,
  stabilise: false,
  trim: null,
}

export function createClipItem(file: File): ClipItem {
  return {
    id: crypto.randomUUID(),
    file,
    status: 'reading',
    facts: null,
    settings: { ...DEFAULT_CLIP_SETTINGS },
    progress: null,
    message: null,
    result: null,
    recordedAt: recordedAtOf(file),
    job: null,
  }
}

export function clipOutputBase(item: ClipItem): string {
  return outputBaseName(item.file.name)
}

export function isBusy(item: ClipItem): boolean {
  return item.status === 'waiting' || item.status === 'converting' || item.status === 'paused' || item.status === 'saving'
}

export function plainCopy<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T
}

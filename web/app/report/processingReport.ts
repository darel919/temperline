// SPDX-License-Identifier: AGPL-3.0-only

import type { ClipFacts, ClipSettings, ConversionReport, DeviceReport, OutputSettings } from '~/engine/contract'
import { browserName } from '~/device/tier'

export interface ProcessingReport {
  fileName: string
  sizeBytes: number
  facts: ClipFacts | null
  settings: { clip: ClipSettings; output: OutputSettings }
  browser: string | null
  device: DeviceReport | null
  result: ConversionReport
  savedAs: string | null
}

export interface ReportInput {
  fileName: string
  sizeBytes: number
  facts: ClipFacts | null
  clip: ClipSettings
  output: OutputSettings
  device: DeviceReport | null
  result: ConversionReport
  savedAs: string | null
}

export function buildProcessingReport(input: ReportInput): ProcessingReport {
  return {
    fileName: input.fileName,
    sizeBytes: input.sizeBytes,
    facts: input.facts,
    settings: { clip: input.clip, output: input.output },
    browser: input.device ? browserName(input.device.userAgent) : null,
    device: input.device,
    result: input.result,
    savedAs: input.savedAs,
  }
}

export function reportFileName(base: string): string {
  return `${base}.report.json`
}

export function reportBlob(report: ProcessingReport): Blob {
  return new Blob([JSON.stringify(report, null, 2)], { type: 'application/json' })
}

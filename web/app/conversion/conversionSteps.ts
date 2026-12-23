// SPDX-License-Identifier: AGPL-3.0-only

import { plainCopy, type ClipItem } from '~/clips/clipItem'
import type { OutputSettings, Progress } from '~/engine/contract'
import { runEngineJob, type JobOutcome } from '~/conversion/engineJob'

export const SAMPLE_SECONDS = 30

export function sampleBaseName(base: string, sampleSeconds: number | null): string {
  return sampleSeconds === null ? base : `${base} (sample)`
}

export interface ConvertJob {
  id: string
  clip: ClipItem
  output: OutputSettings
  sampleSeconds: number | null
  outputName: string
  recordedAt: number | null
  jobId: string | null
  onProgress: (progress: Progress) => void
}

export function runConvertJob(job: ConvertJob): Promise<JobOutcome> {
  return runEngineJob(
    {
      type: 'convert',
      id: job.id,
      file: job.clip.file,
      clip: plainCopy(job.clip.settings),
      output: plainCopy(job.output),
      sampleSeconds: job.sampleSeconds,
      outputName: job.outputName,
      recordedAt: job.recordedAt,
      jobId: job.jobId,
    },
    (event) => job.onProgress(event.progress),
  )
}

// SPDX-License-Identifier: AGPL-3.0-only

import { runEngineJob } from '~/conversion/engineJob'
import { postToEngine } from '~/conversion/engineClient'
import { DEFAULT_CLIP_SETTINGS } from '~/clips/clipItem'
import type { ConversionReport } from '~/engine/contract'
import { removeOpfsFile } from '~/output/opfs'
import { DEFAULT_APP_SETTINGS } from '~/settings/appSettings'

export const BENCHMARK_SECONDS = 10

const CLIP_PATH = '/bench/pal-10s.mpg'

export async function runBenchmark(): Promise<ConversionReport> {
  const response = await fetch(CLIP_PATH)
  if (!response.ok) throw new Error(`The test clip couldn't be loaded (${response.status}).`)
  const file = new File([await response.blob()], 'pal-10s.mpg', { lastModified: 0 })
  const outputName = `benchmark-${crypto.randomUUID()}.mp4`
  try {
    const outcome = await runEngineJob({
      type: 'convert',
      id: crypto.randomUUID(),
      file,
      clip: { ...DEFAULT_CLIP_SETTINGS },
      output: { ...DEFAULT_APP_SETTINGS.output },
      sampleSeconds: null,
      outputName,
      recordedAt: null,
      jobId: null,
    })
    if (outcome.type === 'done') {
      await removeOpfsFile(outputName)
      return outcome.report
    }
    throw new Error(outcome.type === 'failed' ? outcome.message : 'The speed test did not finish.')
  } finally {
    postToEngine({ type: 'release', id: crypto.randomUUID(), file })
  }
}

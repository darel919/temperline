// SPDX-License-Identifier: AGPL-3.0-only

import { clipOutputBase, type ClipItem } from '~/clips/clipItem'
import type { OutputSettings } from '~/engine/contract'
import type { JobOutcome } from '~/conversion/engineJob'
import { sampleBaseName } from '~/conversion/conversionSteps'
import { messageOf } from '~/feedback/messageOf'
import { codecNote } from '~/device/codec'
import { saveClipOutput, type SaveTarget } from '~/output/saveClipOutput'
import type { Jobs } from '~/jobs/useJobs'

export type ClipOutcome = 'done' | 'failed' | 'cancelled'

export interface Delivery {
  clipSettings: ClipItem['settings']
  output: OutputSettings
  sampleSeconds: number | null
  outputName: string
}

export function failClip(clip: ClipItem, message: string): ClipOutcome {
  clip.status = 'failed'
  clip.message = message
  return 'failed'
}

export async function deliver(
  clip: ClipItem,
  delivery: Delivery,
  outcome: JobOutcome,
  target: SaveTarget,
  jobs: Jobs,
): Promise<ClipOutcome> {
  clip.progress = null
  if (outcome.type === 'cancelled') {
    await jobs.settle(clip)
    clip.status = 'cancelled'
    return 'cancelled'
  }
  if (outcome.type === 'failed') return failClip(clip, outcome.message)
  if (outcome.type !== 'done') return failClip(clip, 'The engine did not finish the clip.')
  clip.status = 'saving'
  const result = {
    report: outcome.report,
    clip: delivery.clipSettings,
    output: delivery.output,
  }
  let savedName: string
  try {
    savedName = await saveClipOutput(outcome.file, sampleBaseName(clipOutputBase(clip), delivery.sampleSeconds), target)
  } catch (error) {
    clip.result = { ...result, opfsPath: outcome.file, savedName: delivery.outputName }
    return failClip(clip, `Couldn't save to the folder. ${messageOf(error)} Use Download to keep the converted file.`)
  }
  clip.result = { ...result, opfsPath: target.destination === 'download' ? outcome.file : null, savedName }
  await jobs.settle(clip)
  const sampled = delivery.sampleSeconds !== null
  clip.status = sampled ? 'ready' : 'done'
  const notes = [sampled ? `Sample saved as ${savedName}.` : null, codecNote(delivery.output.format, outcome.report.codec)]
  clip.message = notes.filter(Boolean).join(' ') || null
  return 'done'
}

// SPDX-License-Identifier: AGPL-3.0-only

import { computed, reactive, ref, toRaw, type Ref } from 'vue'
import { clipOutputBase, isBusy, plainCopy, type ClipItem } from '~/clips/clipItem'
import { messageOf } from '~/feedback/messageOf'
import type { ClipQueue } from '~/clips/useClipQueue'
import type { DeviceReport, OutputSettings } from '~/engine/contract'
import { sendEngineCommand } from '~/conversion/engineJob'
import { postToEngine } from '~/conversion/engineClient'
import { deliver, type ClipOutcome } from '~/conversion/deliver'
import { fileKey } from '~/engine/jobs/sessionPool'
import type { Jobs } from '~/jobs/useJobs'
import { runConvertJob, sampleBaseName, SAMPLE_SECONDS } from '~/conversion/conversionSteps'
import { preflight } from '~/conversion/preflight'
import { notify, showBlocking } from '~/feedback/notices'
import { buildProcessingReport, reportBlob, reportFileName } from '~/report/processingReport'
import { downloadFile } from '~/output/downloadFile'
import { readOpfsFile, removeOpfsFile } from '~/output/opfs'
import type { OutputFolder } from '~/output/useOutputFolder'
import type { AppSettings, OutputDestination } from '~/settings/appSettings'
import { isDomError } from '~/storage/domErrors'

export type PauseReason = 'user' | 'tab' | 'battery'

interface ActiveJob {
  id: string
  clip: ClipItem
}

interface RunSummary {
  converted: number
  failures: string[]
}

export interface ConversionDeps {
  queue: ClipQueue
  settings: Ref<AppSettings>
  device: Ref<DeviceReport | null>
  folder: OutputFolder
  confirmCpuOnly: () => Promise<boolean>
  jobs: Jobs
  benchmarking: Ref<boolean>
}

const PAUSE_PRIORITY: PauseReason[] = ['battery', 'user', 'tab']

const PAUSE_MESSAGES: Record<PauseReason, string> = {
  battery: 'Paused: the battery is below 20%. Plug in to continue.',
  user: 'Paused.',
  tab: 'Paused while the tab was hidden. It resumes when you return.',
}

export function useConversion(deps: ConversionDeps) {
  const running = ref(false)
  const holds = reactive(new Set<PauseReason>())
  const paused = computed(() => holds.size > 0)
  const destination = computed<OutputDestination>(() =>
    deps.folder.supported && deps.settings.value.destination === 'folder' ? 'folder' : 'download',
  )
  let active: ActiveJob | null = null
  let stopRequested = false

  function outputSettings(): OutputSettings {
    return plainCopy(deps.settings.value.output)
  }

  async function discardResult(clip: ClipItem): Promise<void> {
    const path = clip.result?.opfsPath
    clip.result = null
    if (!path) return
    try {
      await removeOpfsFile(path)
    } catch (error) {
      if (!isDomError(error, 'NotFoundError')) throw error
    }
  }

  function syncClipStatus(): void {
    if (!active) return
    const reason = PAUSE_PRIORITY.find((candidate) => holds.has(candidate))
    if (reason) {
      active.clip.status = 'paused'
      active.clip.message = PAUSE_MESSAGES[reason]
    } else if (active.clip.status === 'paused') {
      active.clip.status = 'converting'
      active.clip.message = null
    }
  }

  function hold(reason: PauseReason): void {
    if (!running.value || holds.has(reason)) return
    const wasFree = holds.size === 0
    holds.add(reason)
    if (wasFree && active) sendEngineCommand('pause', active.id)
    syncClipStatus()
  }

  function release(reason: PauseReason): void {
    if (!holds.delete(reason)) return
    if (holds.size === 0 && active) sendEngineCommand('resume', active.id)
    syncClipStatus()
  }

  async function convertClip(clip: ClipItem, sampleSeconds: number | null): Promise<ClipOutcome> {
    await discardResult(clip)
    const base = sampleBaseName(clipOutputBase(clip), sampleSeconds)
    const prepared = await deps.jobs.prepare(clip, base, outputSettings(), sampleSeconds === null)
    const id = crypto.randomUUID()
    const delivery = {
      clipSettings: plainCopy(clip.settings),
      output: prepared.output,
      sampleSeconds,
      outputName: prepared.outputName,
    }
    active = { id, clip }
    clip.status = 'converting'
    clip.message = null
    const pending = runConvertJob({
      id,
      clip,
      output: prepared.output,
      sampleSeconds,
      outputName: prepared.outputName,
      recordedAt: prepared.recordedAt,
      jobId: prepared.id,
      onProgress: (progress) => {
        clip.progress = progress
      },
    })
    if (holds.size > 0) sendEngineCommand('pause', id)
    syncClipStatus()
    const outcome = await pending
    active = null
    const target = { destination: destination.value, directory: deps.folder.handle.value }
    return deliver(clip, delivery, outcome, target, deps.jobs)
  }

  interface RunSummaryInput {
    clips: ClipItem[]
    sampleSeconds: number | null
  }

  async function runClips({ clips, sampleSeconds }: RunSummaryInput): Promise<RunSummary> {
    const summary: RunSummary = { converted: 0, failures: [] }
    for (const clip of clips) {
      if (stopRequested) {
        clip.status = 'ready'
        continue
      }
      const outcome = await convertClip(clip, sampleSeconds)
      if (outcome === 'done') summary.converted += 1
      if (outcome === 'failed') summary.failures.push(`${clip.file.name}: ${clip.message ?? 'failed'}`)
    }
    return summary
  }

  function endRun(clips: ClipItem[]): void {
    running.value = false
    holds.clear()
    active = null
    for (const clip of clips) {
      if (clip.status === 'waiting') clip.status = 'ready'
    }
  }

  function reportSummary(summary: RunSummary, sampleSeconds: number | null): void {
    if (summary.failures.length > 0) {
      showBlocking(`${summary.failures.length} clip${summary.failures.length === 1 ? '' : 's'} didn't convert`, summary.failures.slice(0, 5))
    } else if (sampleSeconds === null && summary.converted > 0) {
      notify(`${summary.converted} clip${summary.converted === 1 ? '' : 's'} converted.`)
    }
  }

  async function begin(clips: ClipItem[], sampleSeconds: number | null): Promise<void> {
    running.value = true
    stopRequested = false
    let summary: RunSummary | null = null
    try {
      const approved = await preflight({
        device: deps.device.value,
        output: outputSettings(),
        destination: destination.value,
        folder: deps.folder,
        clips,
        confirmCpuOnly: deps.confirmCpuOnly,
      })
      if (approved) {
        for (const clip of clips) clip.status = 'waiting'
        summary = await runClips({ clips, sampleSeconds })
      }
    } catch (error) {
      showBlocking('Conversion stopped', [messageOf(error)])
    } finally {
      endRun(clips)
    }
    if (summary) reportSummary(summary, sampleSeconds)
  }

  async function start(): Promise<void> {
    if (running.value) return
    if (deps.benchmarking.value) {
      notify('Wait for the speed test to finish, then convert.', 'info')
      return
    }
    const ready = deps.queue.clips.value.filter((clip) => clip.status === 'ready')
    if (ready.length === 0) {
      notify('Add a clip to convert it.', 'info')
      return
    }
    await begin(ready, null)
  }

  async function sample(clip: ClipItem): Promise<void> {
    if (running.value || deps.benchmarking.value || clip.status !== 'ready') return
    await begin([clip], SAMPLE_SECONDS)
  }

  function stop(): void {
    if (!running.value) return
    stopRequested = true
    if (active) sendEngineCommand('cancel', active.id)
  }

  function togglePause(): void {
    if (paused.value) {
      release('user')
      release('tab')
      return
    }
    hold('user')
  }

  async function removeClip(clip: ClipItem): Promise<void> {
    if (isBusy(clip)) return
    await discardResult(clip)
    await deps.jobs.settle(clip)
    deps.queue.remove(clip.id)
    const key = fileKey(clip.file)
    if (!deps.queue.clips.value.some((other) => fileKey(other.file) === key)) {
      postToEngine({ type: 'release', id: crypto.randomUUID(), file: toRaw(clip.file) })
    }
  }

  async function downloadResult(clip: ClipItem): Promise<void> {
    const result = clip.result
    if (!result?.opfsPath) return
    downloadFile(await readOpfsFile(result.opfsPath), result.savedName)
    await deps.jobs.settle(clip)
  }

  function downloadReport(clip: ClipItem): void {
    const result = clip.result
    if (!result) return
    const report = buildProcessingReport({
      fileName: clip.file.name,
      sizeBytes: clip.file.size,
      facts: clip.facts,
      clip: result.clip,
      output: result.output,
      device: deps.device.value,
      result: result.report,
      savedAs: result.savedName,
    })
    downloadFile(reportBlob(report), reportFileName(clipOutputBase(clip)))
  }

  return {
    running,
    paused,
    destination,
    start,
    sample,
    stop,
    togglePause,
    pauseForTab: () => hold('tab'),
    resumeAfterTab: () => release('tab'),
    pauseForBattery: () => hold('battery'),
    resumeAfterBattery: () => release('battery'),
    batteryHolds: () => holds.has('battery'),
    removeClip,
    downloadResult,
    downloadReport,
  }
}

export type Conversion = ReturnType<typeof useConversion>

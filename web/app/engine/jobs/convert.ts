// SPDX-License-Identifier: AGPL-3.0-only

import { ConversionRequest, type ConversionSummary, type JobControl } from '../generated/temperline_wasm'
import type { ConversionReport, EngineMessage, Progress } from '../contract'
import { preferredFamily } from '../encoder/codecs'
import { EncoderBridge } from '../encoder/encoderBridge'
import type { CodecFamily, CodecName } from '../encoder/protocol'
import { NO_ENCODER } from '../encoder/videoSession'
import { forcedPath, pathName } from '../forcedPath'
import type { JobSignal } from '../jobSignal'
import { CheckpointStore } from '../io/checkpointStore'
import { OutputFile } from '../io/outputFile'
import { clipOptions, outputOptions } from './options'
import { progressReporter } from './progress'
import { sessionFor } from './sessions'

type ConvertRequest = Extract<EngineMessage, { type: 'convert' }>

const MILLISECONDS = 1000
const STALE_PROGRESS = 'saved progress does not match'

function stageSeconds(summary: ConversionSummary): ConversionReport['stageSeconds'] {
  const stages = {
    decode: summary.decodeSeconds,
    filter: summary.filterSeconds,
    encode: summary.encodeSeconds,
    mux: summary.muxSeconds,
  }
  return Object.values(stages).some((seconds) => seconds > 0) ? stages : null
}

function reportOf(request: ConvertRequest, summary: ConversionSummary, encoder: EncoderBridge, wallSeconds: number): ConversionReport {
  if (!encoder.choice) throw new Error('The video encoder never started.')
  return {
    outputName: request.outputName,
    codec: encoder.choice.codec,
    hardwareEncoder: encoder.choice.hardware,
    filterPath: pathName(summary.path),
    frames: summary.frames,
    wallSeconds,
    stageSeconds: stageSeconds(summary),
    repairedDamage: summary.repairedDamage,
  }
}

function conversionRequest(request: ConvertRequest, family: 'hevc' | 'h264'): ConversionRequest {
  const clip = clipOptions(request.clip)
  const output = outputOptions(request.output, family)
  const options = new ConversionRequest(clip, output)
  clip.free()
  output.free()
  if (request.recordedAt !== null) options.setRecordedAt(request.recordedAt)
  if (request.sampleSeconds !== null) options.setSampleSeconds(request.sampleSeconds)
  const path = forcedPath()
  if (path !== undefined) options.forcePath(path)
  return options
}

interface Attempt {
  request: ConvertRequest
  family: CodecFamily
  pinned: CodecName | null
  control: JobControl
  onProgress: (progress: Progress) => void
}

async function attempt({ request, family, pinned, control, onProgress }: Attempt): Promise<ConversionReport> {
  const session = sessionFor(request.file)
  const encoder = await EncoderBridge.start(family, pinned)
  try {
    const store = request.jobId ? await CheckpointStore.open(request.jobId, () => encoder.choice?.codec ?? null) : null
    const sink = await OutputFile.create(request.outputName)
    try {
      const started = performance.now()
      const summary = await session.convert(
        conversionRequest(request, family),
        encoder,
        sink,
        store,
        control.share(),
        progressReporter(onProgress),
      )
      const result = reportOf(request, summary, encoder, (performance.now() - started) / MILLISECONDS)
      summary.free()
      await sink.commit()
      return result
    } catch (error) {
      await sink.discard()
      throw error
    }
  } finally {
    encoder.close()
  }
}

function isStale(error: unknown): boolean {
  const message = error instanceof Error ? error.message : String(error)
  return message.includes(STALE_PROGRESS) || message.startsWith(NO_ENCODER)
}

export async function convertClip(
  request: ConvertRequest,
  control: JobControl,
  signal: JobSignal,
  onProgress: (progress: Progress) => void,
): Promise<ConversionReport> {
  const family = await preferredFamily(request.output.format)
  const pinned = request.jobId ? await CheckpointStore.codecOf(request.jobId) : null
  const shared = control.share()
  control.watch(() => signal.apply(shared))
  try {
    return await attempt({ request, family, pinned, control, onProgress })
  } catch (error) {
    if (!request.jobId || !pinned || !isStale(error)) throw error
    await (await CheckpointStore.open(request.jobId, () => null)).clear()
    return await attempt({ request, family, pinned: null, control, onProgress })
  } finally {
    control.unwatch()
  }
}

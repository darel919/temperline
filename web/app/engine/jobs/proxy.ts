// SPDX-License-Identifier: AGPL-3.0-only

import type { ProxyFrame } from '../generated/temperline_wasm'
import type { WorkerEvent, WorkerRequest } from '../contract'
import { ProxyEncoder } from '../encoder/proxyEncoder'
import { forcedPath } from '../forcedPath'
import { FileSource } from '../io/fileSource'
import { clipOptions, outputOptions } from './options'
import { sessionFor } from './sessions'

type ProxyRequest = Extract<WorkerRequest, { type: 'proxy' }>

const POST_INTERVAL_MS = 250
const TRIAL_MS = 4000
const SLOWEST_SPEED = 0.5

interface Source {
  pal: boolean
  frameRate: number
  durationSeconds: number
}

async function sourceOf(file: File): Promise<Source> {
  const facts = await sessionFor(file).facts()
  const fields = facts.fieldOrder === 'progressive' ? 1 : 2
  const source = {
    pal: facts.rateNumerator === 25,
    frameRate: (facts.rateNumerator / facts.rateDenominator) * fields,
    durationSeconds: facts.durationSeconds,
  }
  facts.free()
  return source
}

export async function streamProxy(
  request: ProxyRequest,
  post: (event: WorkerEvent, transfer?: Transferable[]) => void,
  stopped: () => boolean,
): Promise<boolean> {
  const { id, file } = request
  const source = await sourceOf(file)
  const proxy = await sessionFor(file).proxy(
    new FileSource(file),
    clipOptions(request.clip),
    outputOptions(request.output, 'h264'),
    forcedPath(),
  )
  if (!proxy) return false
  let encoder = null as ProxyEncoder | null
  let size = { width: 0, height: 0 }
  let started = 0
  let posted = 0

  function flushChunks(): void {
    const chunks = encoder?.take() ?? []
    posted = performance.now()
    if (chunks.length === 0 || stopped()) return
    post({ type: 'proxyChunks', id, ...size, chunks }, chunks.map((chunk) => chunk.data.buffer))
  }

  async function encode(frame: ProxyFrame): Promise<boolean> {
    size = { width: frame.width, height: frame.height }
    encoder ??= await ProxyEncoder.open({ ...size, ...source })
    if (!encoder) return false
    await encoder.encode(frame.takeData(), frame.seconds)
    return true
  }

  try {
    while (!stopped()) {
      const frame = await proxy.nextFrame()
      if (!frame) break
      started ||= performance.now()
      const elapsed = performance.now() - started
      const tooSlow = elapsed > TRIAL_MS && (frame.seconds * 1000) / elapsed < SLOWEST_SPEED
      const encoded = !tooSlow && (await encode(frame))
      frame.free()
      if (!encoded) return false
      if (performance.now() - posted >= POST_INTERVAL_MS) flushChunks()
    }
    if (stopped()) return false
    await encoder?.flush()
    flushChunks()
    return true
  } finally {
    encoder?.close()
    proxy.free()
  }
}

// SPDX-License-Identifier: AGPL-3.0-only

import { JobControl } from './generated/temperline_wasm'
import type { EngineMessage, WorkerEvent } from './contract'
import { convertClip } from './jobs/convert'
import { renderPreview } from './jobs/preview'
import { probeFacts } from './jobs/probe'
import { ProxyQueue } from './jobs/proxyQueue'
import { releaseSession } from './jobs/sessions'
import { JobSignal } from './jobSignal'
import { loadEngine } from './loadEngine'

type ConvertMessage = Extract<EngineMessage, { type: 'convert' }>

let lookups: Promise<void> = Promise.resolve()
const proxies = new ProxyQueue(post, fail)

function post(event: WorkerEvent, transfer: Transferable[] = []): void {
  self.postMessage(event, { transfer })
}

function sentence(error: unknown): string {
  const text = error instanceof Error ? error.message : String(error)
  return `${text.charAt(0).toUpperCase()}${text.slice(1).replace(/\.$/, '')}.`
}

function fail(id: string, error: unknown): void {
  post({ type: 'failed', id, message: sentence(error) })
  if (error instanceof WebAssembly.RuntimeError) {
    setTimeout(() => {
      throw error
    })
  }
}

async function convert(request: ConvertMessage): Promise<void> {
  const { id } = request
  let control: JobControl | null = null
  try {
    await loadEngine()
    control = new JobControl()
    const signal = new JobSignal(request.signal)
    const report = await convertClip(request, control, signal, (progress) => post({ type: 'progress', id, progress }))
    post({ type: 'done', id, file: request.outputName, report })
  } catch (error) {
    if (control?.isCancelled()) post({ type: 'cancelled', id })
    else fail(id, error)
  } finally {
    control?.free()
  }
}

async function lookup(request: Extract<EngineMessage, { type: 'probe' | 'preview' | 'release' }>): Promise<void> {
  try {
    await loadEngine()
    if (request.type === 'release') {
      await proxies.drained(request.file)
      releaseSession(request.file)
      return
    }
    if (request.type === 'probe') {
      post({ type: 'probed', id: request.id, facts: await probeFacts(request.file) })
      return
    }
    const { before, after } = await renderPreview(request)
    post({ type: 'previewed', id: request.id, before, after, reduced: !request.fullQuality }, [before, after])
  } catch (error) {
    fail(request.id, error)
  }
}

self.onmessage = (event: MessageEvent<EngineMessage>) => {
  const request = event.data
  if (request.type === 'convert') void convert(request)
  else if (request.type === 'proxy') proxies.start(request)
  else if (request.type === 'stopProxy') proxies.stop(request.id)
  else lookups = lookups.then(() => lookup(request))
}

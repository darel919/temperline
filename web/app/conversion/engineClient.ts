// SPDX-License-Identifier: AGPL-3.0-only

import type { EngineMessage, WorkerEvent, WorkerRequest } from '~/engine/contract'
import { JobSignal } from '~/engine/jobSignal'

type EngineListener = (event: WorkerEvent) => void

const TERMINAL_EVENTS = new Set<WorkerEvent['type']>(['probed', 'previewed', 'proxyEnded', 'done', 'cancelled', 'failed'])

const listeners = new Set<EngineListener>()
const pending = new Set<string>()
const signals = new Map<string, JobSignal>()
let worker: Worker | null = null

function dispatch(event: WorkerEvent): void {
  if (TERMINAL_EVENTS.has(event.type)) {
    pending.delete(event.id)
    signals.delete(event.id)
  }
  for (const listener of listeners) listener(event)
}

function failPending(message: string): void {
  for (const id of pending) dispatch({ type: 'failed', id, message })
}

function crash(message: string): void {
  worker?.terminate()
  worker = null
  failPending(message)
}

function createWorker(): Worker {
  const name = new URLSearchParams(location.search).get('path') ?? ''
  const created = new Worker(new URL('~/engine/worker.ts', import.meta.url), { type: 'module', name })
  created.addEventListener('message', (message: MessageEvent<WorkerEvent>) => dispatch(message.data))
  created.addEventListener('error', (event: ErrorEvent) => crash(event.message || 'The engine stopped unexpectedly.'))
  created.addEventListener('messageerror', () => crash('The engine sent a message that could not be read.'))
  return created
}

function send(message: EngineMessage): void {
  worker ??= createWorker()
  if (message.type !== 'release' && message.type !== 'stopProxy') pending.add(message.id)
  worker.postMessage(message)
}

export function postToEngine(request: WorkerRequest): void {
  if (request.type === 'probe' || request.type === 'preview' || request.type === 'proxy') {
    send(request)
  } else if (request.type === 'release' || request.type === 'stopProxy') {
    if (worker) send(request)
  } else if (request.type === 'convert') {
    if (!crossOriginIsolated) {
      dispatch({ type: 'failed', id: request.id, message: 'This page is not cross-origin isolated, so conversion cannot run.' })
      return
    }
    const signal = new JobSignal()
    signals.set(request.id, signal)
    send({ ...request, signal: signal.buffer })
  } else {
    signals.get(request.id)?.send(request.type)
  }
}

export function onEngineEvent(listener: EngineListener): () => void {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

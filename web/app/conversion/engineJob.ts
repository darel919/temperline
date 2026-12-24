// SPDX-License-Identifier: AGPL-3.0-only

import type { WorkerEvent, WorkerRequest } from '~/engine/contract'
import { onEngineEvent, postToEngine } from '~/conversion/engineClient'

export type JobOutcome = Exclude<WorkerEvent, { type: 'progress' | 'proxyChunks' }>
export type ProgressEvent = Extract<WorkerEvent, { type: 'progress' }>

export function runEngineJob(request: WorkerRequest, onProgress?: (event: ProgressEvent) => void): Promise<JobOutcome> {
  return new Promise((resolve) => {
    const stop = onEngineEvent((event) => {
      if (event.id !== request.id) return
      if (event.type === 'progress') {
        onProgress?.(event)
        return
      }
      if (event.type === 'proxyChunks') return
      stop()
      resolve(event)
    })
    postToEngine(request)
  })
}

export function sendEngineCommand(type: 'pause' | 'resume' | 'cancel', id: string): void {
  postToEngine({ type, id })
}

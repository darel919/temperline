// SPDX-License-Identifier: AGPL-3.0-only

import type { WorkerEvent, WorkerRequest } from '../contract'
import { loadEngine } from '../loadEngine'
import { streamProxy } from './proxy'
import { fileKey } from './sessionPool'

type ProxyRequest = Extract<WorkerRequest, { type: 'proxy' }>

export class ProxyQueue {
  private tail: Promise<void> = Promise.resolve()
  private readonly wanted = new Map<string, string>()
  private running: { key: string; done: Promise<void> } | null = null

  constructor(
    private readonly post: (event: WorkerEvent, transfer?: Transferable[]) => void,
    private readonly fail: (id: string, error: unknown) => void,
  ) {}

  start(request: ProxyRequest): void {
    const key = fileKey(request.file)
    this.wanted.set(request.id, key)
    this.tail = this.tail.then(() => {
      this.running = { key, done: this.run(request) }
      return this.running.done
    })
  }

  stop(id: string): void {
    this.wanted.delete(id)
  }

  async drained(file: File): Promise<void> {
    const key = fileKey(file)
    for (const [id, held] of this.wanted) {
      if (held === key) this.wanted.delete(id)
    }
    if (this.running?.key === key) await this.running.done
  }

  private async run(request: ProxyRequest): Promise<void> {
    const { id } = request
    const stopped = () => !this.wanted.has(id)
    try {
      await loadEngine()
      const complete = !stopped() && (await streamProxy(request, this.post, stopped))
      if (stopped()) this.post({ type: 'cancelled', id })
      else this.post({ type: 'proxyEnded', id, complete })
    } catch (error) {
      this.fail(id, error)
    } finally {
      this.wanted.delete(id)
    }
  }
}

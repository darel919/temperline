// SPDX-License-Identifier: AGPL-3.0-only

import type { JobCommand } from './contract'

const STATES: Record<JobCommand, number> = { resume: 0, pause: 1, cancel: 2 }

export class JobSignal {
  private readonly state: Int32Array
  private waiting = false

  constructor(readonly buffer: SharedArrayBuffer = new SharedArrayBuffer(Int32Array.BYTES_PER_ELEMENT)) {
    this.state = new Int32Array(buffer)
  }

  send(command: JobCommand): void {
    if (Atomics.load(this.state, 0) === STATES.cancel) return
    Atomics.store(this.state, 0, STATES[command])
    Atomics.notify(this.state, 0)
  }

  apply(job: Record<JobCommand, () => void>): void {
    const current = Atomics.load(this.state, 0)
    if (current === STATES.cancel) {
      job.cancel()
      return
    }
    if (current !== STATES.pause || this.waiting) return
    this.waiting = true
    job.pause()
    const wait = Atomics.waitAsync(this.state, 0, STATES.pause)
    void Promise.resolve(wait.value).then(() => {
      this.waiting = false
      job.resume()
      this.apply(job)
    })
  }
}

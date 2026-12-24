// SPDX-License-Identifier: AGPL-3.0-only

import { HEADER_SLOT, MAILBOX_BYTES, PREFIX_BYTES, STATE_SLOT, type EncodedChunk, type ReplyHeader } from './protocol'

const WAIT_LIMIT_MS = 60_000

export class Mailbox {
  readonly buffer: SharedArrayBuffer
  private readonly slots: Int32Array
  private readonly bytes: Uint8Array

  constructor(buffer: SharedArrayBuffer = new SharedArrayBuffer(MAILBOX_BYTES)) {
    this.buffer = buffer
    this.slots = new Int32Array(buffer, 0, PREFIX_BYTES / 4)
    this.bytes = new Uint8Array(buffer, PREFIX_BYTES)
  }

  clear(): void {
    Atomics.store(this.slots, STATE_SLOT, 0)
  }

  ready(): boolean {
    return Atomics.load(this.slots, STATE_SLOT) === 1
  }

  post(header: ReplyHeader, chunks: EncodedChunk[]): void {
    const text = new TextEncoder().encode(JSON.stringify(header))
    this.bytes.set(text, 0)
    let offset = text.length
    for (const chunk of chunks) {
      this.bytes.set(chunk.data, offset)
      offset += chunk.data.length
    }
    Atomics.store(this.slots, HEADER_SLOT, text.length)
    Atomics.store(this.slots, STATE_SLOT, 1)
    Atomics.notify(this.slots, STATE_SLOT)
  }

  room(header: ReplyHeader): number {
    return this.bytes.length - new TextEncoder().encode(JSON.stringify(header)).length
  }

  take(): { header: ReplyHeader; chunks: EncodedChunk[] } {
    if (Atomics.wait(this.slots, STATE_SLOT, 0, WAIT_LIMIT_MS) === 'timed-out') {
      throw new Error('The video encoder stopped responding.')
    }
    const length = Atomics.load(this.slots, HEADER_SLOT)
    const header = JSON.parse(new TextDecoder().decode(this.bytes.slice(0, length))) as ReplyHeader
    let offset = length
    const chunks = header.chunks.map(({ timestamp, keyframe, length: size }) => {
      const data = this.bytes.slice(offset, offset + size)
      offset += size
      return { data, timestamp, keyframe }
    })
    return { header, chunks }
  }
}

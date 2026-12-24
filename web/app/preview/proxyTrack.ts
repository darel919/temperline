// SPDX-License-Identifier: AGPL-3.0-only

import type { ProxyChunk } from '~/engine/contract'

export class ProxyTrack {
  readonly chunks: ProxyChunk[] = []
  complete = false
  bytes = 0

  constructor(
    readonly width: number,
    readonly height: number,
  ) {}

  add(chunks: ProxyChunk[]): void {
    for (const chunk of chunks) {
      this.chunks.push(chunk)
      this.bytes += chunk.data.byteLength
    }
  }

  get readySeconds(): number {
    return this.chunks.at(-1)?.seconds ?? 0
  }

  covers(seconds: number): boolean {
    return this.chunks.length > 0 && (this.complete || seconds <= this.readySeconds)
  }

  indexAt(seconds: number): number {
    let low = 0
    let high = this.chunks.length - 1
    while (low < high) {
      const middle = Math.ceil((low + high) / 2)
      if (this.chunks[middle]!.seconds <= seconds) low = middle
      else high = middle - 1
    }
    return this.chunks.length === 0 ? -1 : low
  }

  keyIndexBefore(index: number): number {
    let found = index
    while (found > 0 && !this.chunks[found]!.keyframe) found -= 1
    return found
  }
}

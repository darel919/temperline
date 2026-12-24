// SPDX-License-Identifier: AGPL-3.0-only

import { PROXY_CODEC } from '~/engine/encoder/proxyCodec'
import type { ProxyTrack } from '~/preview/proxyTrack'

export interface PicturePair {
  before: ImageBitmap
  after: ImageBitmap
}

const LOOKAHEAD = 6
const STALL_MS = 100
const MICROSECONDS = 1_000_000

export class ProxyDecoder {
  private readonly frames: VideoFrame[] = []
  private decoder: VideoDecoder | null = null
  private failure: Error | null = null
  private next = 0
  private needsKey = true
  private wake: (() => void) | null = null
  private tail: Promise<unknown> = Promise.resolve()

  constructor(readonly track: ProxyTrack) {}

  picturesAt(seconds: number): Promise<PicturePair | null> {
    const pictures = this.tail.then(() => this.decodeAt(seconds))
    this.tail = pictures.catch(() => null)
    return pictures
  }

  close(): void {
    this.discardFrames()
    if (this.decoder && this.decoder.state !== 'closed') this.decoder.close()
    this.decoder = null
    this.wake?.()
  }

  private async decodeAt(seconds: number): Promise<PicturePair | null> {
    const index = this.track.indexAt(seconds)
    if (index < 0) return null
    const wanted = Math.round(this.track.chunks[index]!.seconds * MICROSECONDS)
    this.aim(index, wanted)
    this.feed(index + LOOKAHEAD)
    await this.awaitFrame(wanted)
    if (this.failure) throw this.failure
    while (this.frames.length > 1 && this.frames[1]!.timestamp <= wanted) this.frames.shift()!.close()
    return this.frames[0] ? await split(this.frames[0]) : null
  }

  private aim(index: number, wanted: number): void {
    const key = this.track.keyIndexBefore(index)
    const behind = this.frames[0] !== undefined && wanted < this.frames[0].timestamp
    const jumped = key > this.next
    if (this.decoder?.state === 'configured' && !this.needsKey && !behind && !jumped) return
    this.restart(key)
  }

  private restart(key: number): void {
    this.discardFrames()
    if (!this.decoder || this.decoder.state === 'closed') {
      this.decoder = new VideoDecoder({
        output: (frame) => {
          this.frames.push(frame)
          this.wake?.()
        },
        error: (error) => {
          this.failure = error
          this.wake?.()
        },
      })
    } else {
      this.decoder.reset()
    }
    this.decoder.configure({ codec: PROXY_CODEC, optimizeForLatency: true })
    this.next = key
    this.needsKey = false
  }

  private feed(through: number): void {
    const end = Math.min(through, this.track.chunks.length - 1)
    for (; this.next <= end; this.next += 1) {
      const chunk = this.track.chunks[this.next]!
      this.decoder!.decode(
        new EncodedVideoChunk({
          type: chunk.keyframe ? 'key' : 'delta',
          timestamp: Math.round(chunk.seconds * MICROSECONDS),
          data: chunk.data,
        }),
      )
    }
  }

  private async awaitFrame(wanted: number): Promise<void> {
    const arrived = () => this.failure !== null || this.frames.some((frame) => frame.timestamp >= wanted)
    while (!arrived() && this.decoder?.state === 'configured') {
      this.discardOlderThan(wanted)
      const progressed = await new Promise<boolean>((resolve) => {
        const stalled = setTimeout(() => resolve(false), STALL_MS)
        this.wake = () => {
          clearTimeout(stalled)
          resolve(true)
        }
      })
      this.wake = null
      if (!progressed && !arrived()) {
        this.needsKey = true
        await this.decoder.flush()
        return
      }
    }
  }

  private discardOlderThan(wanted: number): void {
    while (this.frames.length > 1 && this.frames[1]!.timestamp <= wanted) this.frames.shift()!.close()
  }

  private discardFrames(): void {
    for (const frame of this.frames.splice(0)) frame.close()
  }
}

async function split(frame: VideoFrame): Promise<PicturePair> {
  const width = frame.displayWidth / 2
  const height = frame.displayHeight
  const [before, after] = await Promise.all([
    createImageBitmap(frame, 0, 0, width, height),
    createImageBitmap(frame, width, 0, width, height),
  ])
  return { before, after }
}

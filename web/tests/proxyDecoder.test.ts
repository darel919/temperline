// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, expect, test } from 'bun:test'
import { ProxyDecoder } from '../app/preview/proxyDecoder'
import { ProxyTrack } from '../app/preview/proxyTrack'

const WIDTH = 1440
const HEIGHT = 576

function frameAt(timestamp: number) {
  return {
    timestamp,
    displayWidth: WIDTH,
    displayHeight: HEIGHT,
    clone: () => frameAt(timestamp),
    close: () => {},
  }
}

class FakeVideoDecoder {
  state = 'unconfigured'

  constructor(private readonly init: { output: (frame: unknown) => void }) {}

  configure(): void {
    this.state = 'configured'
  }

  reset(): void {
    this.state = 'unconfigured'
  }

  decode(chunk: { timestamp: number }): void {
    queueMicrotask(() => this.init.output(frameAt(chunk.timestamp)))
  }

  flush(): Promise<void> {
    return Promise.resolve()
  }

  close(): void {
    this.state = 'closed'
  }
}

class FakeEncodedVideoChunk {
  constructor(readonly init: { timestamp: number }) {}

  get timestamp(): number {
    return this.init.timestamp
  }
}

function trackOfFrames(count: number): ProxyTrack {
  const track = new ProxyTrack(WIDTH, HEIGHT)
  track.add(
    Array.from({ length: count }, (_, index) => ({
      data: new Uint8Array(1),
      seconds: index * 0.02,
      keyframe: index === 0,
    })),
  )
  return track
}

const originals = {
  VideoDecoder: globalThis.VideoDecoder,
  EncodedVideoChunk: globalThis.EncodedVideoChunk,
  createImageBitmap: globalThis.createImageBitmap,
}

beforeEach(() => {
  Object.assign(globalThis, { VideoDecoder: FakeVideoDecoder, EncodedVideoChunk: FakeEncodedVideoChunk })
})

afterEach(() => {
  Object.assign(globalThis, originals)
})

test('splits the side-by-side picture into before and after halves at the requested time', async () => {
  const decoder = new ProxyDecoder(trackOfFrames(12))
  const pictures = await decoder.picturesAt(0.02)
  expect(pictures?.before).toMatchObject({ left: 0, width: WIDTH / 2, height: HEIGHT })
  expect(pictures?.after).toMatchObject({ left: WIDTH / 2, width: WIDTH / 2, height: HEIGHT })
  expect((pictures?.before.source as { timestamp: number }).timestamp).toBe(20_000)
  decoder.close()
})

test('a picture is ready without waiting for bitmap creation', async () => {
  Object.assign(globalThis, { createImageBitmap: () => new Promise(() => {}) })
  const decoder = new ProxyDecoder(trackOfFrames(12))
  const pictures = await decoder.picturesAt(0.1)
  expect(pictures?.after.left).toBe(WIDTH / 2)
  decoder.close()
})

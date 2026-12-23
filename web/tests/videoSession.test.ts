// SPDX-License-Identifier: AGPL-3.0-only

import { expect, test } from 'bun:test'
import { VideoSession } from '../app/engine/encoder/videoSession'

class Encoder {
  static isConfigSupported = async () => ({ supported: true })
  encodeQueueSize = 0
  state = 'unconfigured'
  private config: { codec: string } | null = null

  constructor(private readonly callbacks: { output: (chunk: unknown) => void }) {}

  configure(config: { codec: string }) {
    this.config = config
  }

  encode() {
    if (this.config?.codec.startsWith('hvc1')) throw new Error('hardware refused')
    this.callbacks.output({ byteLength: 1, timestamp: 0, type: 'key', copyTo: () => undefined })
  }

  async flush() {}

  close() {
    this.state = 'closed'
  }
}

test('a HEVC encoder that claims support and then fails falls back to H.264', async () => {
  Object.assign(globalThis, {
    VideoEncoder: Encoder,
    VideoFrame: class {
      close() {}
    },
  })
  const setup = { family: 'hevc' as const, width: 64, height: 64, tenBitInput: true, frameRate: 50, pal: true, pinned: null }
  const session = await VideoSession.open(setup)
  expect(session.choice.codec).toBe('h264')
})

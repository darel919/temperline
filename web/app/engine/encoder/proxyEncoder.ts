// SPDX-License-Identifier: AGPL-3.0-only

import type { ProxyChunk } from '../contract'
import { isSupported } from './codecs'
import { colourSpace } from './pixels'
import { PROXY_CODEC, proxyBitrate } from './proxyCodec'

export interface ProxySetup {
  width: number
  height: number
  pal: boolean
  frameRate: number
  durationSeconds: number
}

const QUEUE_LIMIT = 4
const MICROSECONDS = 1_000_000

export class ProxyEncoder {
  private readonly encoder: VideoEncoder
  private chunks: ProxyChunk[] = []
  private failure: Error | null = null
  private sent = 0

  private constructor(
    private readonly setup: ProxySetup,
    config: VideoEncoderConfig,
  ) {
    this.encoder = new VideoEncoder({
      output: (chunk) => this.collect(chunk),
      error: (error) => {
        this.failure = error
      },
    })
    this.encoder.configure(config)
  }

  static async open(setup: ProxySetup): Promise<ProxyEncoder | null> {
    const config: VideoEncoderConfig = {
      codec: PROXY_CODEC,
      width: setup.width,
      height: setup.height,
      framerate: setup.frameRate,
      bitrate: proxyBitrate(setup.durationSeconds),
      latencyMode: 'realtime',
      avc: { format: 'annexb' },
    }
    return (await isSupported(config)) ? new ProxyEncoder(setup, config) : null
  }

  async encode(data: Uint8Array, seconds: number): Promise<void> {
    while (this.encoder.encodeQueueSize > QUEUE_LIMIT) {
      await new Promise((resolve) => this.encoder.addEventListener('dequeue', resolve, { once: true }))
    }
    if (this.failure) throw this.failure
    const frame = new VideoFrame(data, {
      format: 'NV12',
      codedWidth: this.setup.width,
      codedHeight: this.setup.height,
      timestamp: Math.round(seconds * MICROSECONDS),
      colorSpace: colourSpace(this.setup.pal),
    })
    try {
      this.encoder.encode(frame, { keyFrame: this.sent % Math.round(this.setup.frameRate) === 0 })
    } finally {
      frame.close()
    }
    this.sent += 1
  }

  take(): ProxyChunk[] {
    return this.chunks.splice(0)
  }

  async flush(): Promise<void> {
    await this.encoder.flush()
    if (this.failure) throw this.failure
  }

  close(): void {
    if (this.encoder.state !== 'closed') this.encoder.close()
  }

  private collect(chunk: EncodedVideoChunk): void {
    const data = new Uint8Array(chunk.byteLength)
    chunk.copyTo(data)
    this.chunks.push({ data, seconds: chunk.timestamp / MICROSECONDS, keyframe: chunk.type === 'key' })
  }
}

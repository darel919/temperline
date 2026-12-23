// SPDX-License-Identifier: AGPL-3.0-only

import { ACCELERATION, candidates, encoderConfig, isSupported } from './codecs'
import { videoFrame, type PlanarPicture } from './pixels'
import type { EncodedChunk, EncoderChoice, EncoderSetup } from './protocol'

export const NO_ENCODER = 'This browser has no video encoder for this picture size.'

const QUEUE_LIMIT = 4
const KEYFRAME_SECONDS = 0.5

export class VideoSession {
  readonly chunks: EncodedChunk[] = []
  description: Uint8Array | null = null
  private failure: Error | null = null
  private sent = 0
  private readonly encoder: VideoEncoder

  private constructor(
    private readonly setup: EncoderSetup,
    readonly choice: EncoderChoice,
    config: VideoEncoderConfig,
  ) {
    this.encoder = new VideoEncoder({
      output: (chunk, metadata) => this.collect(chunk, metadata),
      error: (error) => {
        this.failure = error
      },
    })
    this.encoder.configure(config)
  }

  static reopen(setup: EncoderSetup, choice: EncoderChoice): VideoSession {
    const acceleration = choice.hardware ? 'prefer-hardware' : 'prefer-software'
    return new VideoSession(setup, choice, encoderConfig(choice.codec, setup, acceleration))
  }

  static async open(setup: EncoderSetup): Promise<VideoSession> {
    const refusals: string[] = []
    for (const codec of candidates(setup)) {
      for (const acceleration of ACCELERATION) {
        const config = encoderConfig(codec, setup, acceleration)
        if (!(await isSupported(config))) continue
        const choice = { codec, tenBit: codec === 'hevc10', hardware: acceleration === 'prefer-hardware' }
        try {
          await VideoSession.trial(setup, choice, config)
          return new VideoSession(setup, choice, config)
        } catch (error) {
          refusals.push(`${codec} ${acceleration}: ${error instanceof Error ? error.message : String(error)}`)
        }
      }
    }
    throw new Error([NO_ENCODER, ...refusals].join(' '))
  }

  private static async trial(setup: EncoderSetup, choice: EncoderChoice, config: VideoEncoderConfig): Promise<void> {
    const session = new VideoSession(setup, choice, config)
    const samples = setup.width * setup.height * (setup.tenBitInput ? 2 : 1)
    try {
      const blank = {
        width: setup.width,
        height: setup.height,
        luma: new Uint8Array(samples),
        chroma: new Uint8Array(samples / 2),
        inputTenBit: setup.tenBitInput,
        pal: setup.pal,
      }
      await session.encode(blank, 0)
      await session.flush()
      if (session.chunks.length === 0) throw new Error('no output')
    } finally {
      session.close()
    }
  }

  async encode(picture: PlanarPicture, timestamp: number): Promise<void> {
    this.check()
    while (this.encoder.encodeQueueSize > QUEUE_LIMIT) {
      await new Promise((resolve) => this.encoder.addEventListener('dequeue', resolve, { once: true }))
      this.check()
    }
    const frame = videoFrame(picture, this.choice.tenBit, timestamp)
    const interval = Math.max(1, Math.round(this.setup.frameRate * KEYFRAME_SECONDS))
    try {
      this.encoder.encode(frame, { keyFrame: this.sent % interval === 0 })
    } finally {
      frame.close()
    }
    this.sent += 1
  }

  async flush(): Promise<void> {
    this.check()
    await this.encoder.flush()
    this.check()
  }

  close(): void {
    if (this.encoder.state !== 'closed') this.encoder.close()
  }

  private check(): void {
    if (this.failure) throw this.failure
  }

  private collect(chunk: EncodedVideoChunk, metadata?: EncodedVideoChunkMetadata): void {
    const source = metadata?.decoderConfig?.description
    if (source) {
      const view = ArrayBuffer.isView(source)
        ? new Uint8Array(source.buffer, source.byteOffset, source.byteLength)
        : new Uint8Array(source)
      this.description = view.slice()
    }
    const data = new Uint8Array(chunk.byteLength)
    chunk.copyTo(data)
    this.chunks.push({ data, timestamp: chunk.timestamp, keyframe: chunk.type === 'key' })
  }
}

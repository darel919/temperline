// SPDX-License-Identifier: AGPL-3.0-only

import { Mailbox } from './mailbox'
import type { CodecFamily, CodecName, EncodedChunk, EncoderChoice, EncoderCommand, ReplyHeader } from './protocol'

export class EncoderBridge {
  choice: EncoderChoice | null = null
  private readonly mailbox = new Mailbox()
  private configuration: Uint8Array | undefined
  private awaiting = false

  private constructor(
    private readonly worker: Worker,
    private readonly family: CodecFamily,
    private readonly pinned: CodecName | null,
  ) {}

  static async start(family: CodecFamily, pinned: CodecName | null): Promise<EncoderBridge> {
    const worker = new Worker(new URL('./encoder.worker.ts', import.meta.url), { type: 'module' })
    const bridge = new EncoderBridge(worker, family, pinned)
    await new Promise<void>((resolve, reject) => {
      worker.addEventListener('message', () => resolve(), { once: true })
      worker.addEventListener('error', () => reject(new Error('The video encoder worker did not start.')), { once: true })
      bridge.send({ type: 'connect', mailbox: bridge.mailbox.buffer })
    })
    return bridge
  }

  configure(width: number, height: number, tenBitInput: boolean, frameRate: number, pal: boolean): CodecName {
    const setup = { family: this.family, width, height, tenBitInput, frameRate, pal, pinned: this.pinned }
    this.request({ type: 'configure', setup })
    if (!this.choice) throw new Error('The video encoder did not report its codec.')
    return this.choice.codec
  }

  encode(luma: Uint8Array, chroma: Uint8Array, timestamp: number): EncodedChunk[] {
    const chunks = this.collect()
    this.post({ type: 'encode', luma, chroma, timestamp }, [luma.buffer, chroma.buffer])
    return chunks
  }

  finish(): EncodedChunk[] {
    return this.request({ type: 'finish' })
  }

  description(): Uint8Array | undefined {
    return this.configuration
  }

  close(): void {
    this.worker.terminate()
  }

  private send(command: EncoderCommand, transfer: ArrayBufferLike[] = []): void {
    this.worker.postMessage(command, transfer as Transferable[])
  }

  private post(command: EncoderCommand, transfer: ArrayBufferLike[] = []): void {
    this.mailbox.clear()
    this.send(command, transfer)
    this.awaiting = true
  }

  private receive(): { header: ReplyHeader; chunks: EncodedChunk[] } {
    this.awaiting = false
    const reply = this.mailbox.take()
    if (reply.header.error !== undefined) throw new Error(reply.header.error)
    if (reply.header.choice) this.choice = reply.header.choice
    if (reply.header.description) this.configuration = new Uint8Array(reply.header.description)
    return reply
  }

  private collect(): EncodedChunk[] {
    if (!this.awaiting) return []
    let reply = this.receive()
    const chunks = reply.chunks
    while (reply.header.more) {
      this.post({ type: 'more' })
      reply = this.receive()
      chunks.push(...reply.chunks)
    }
    return chunks
  }

  private request(command: EncoderCommand): EncodedChunk[] {
    const chunks = this.collect()
    this.post(command)
    chunks.push(...this.collect())
    return chunks
  }
}

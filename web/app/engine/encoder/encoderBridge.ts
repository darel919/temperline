// SPDX-License-Identifier: AGPL-3.0-only

import { Mailbox } from './mailbox'
import { MAILBOX_COUNT, type CodecFamily, type CodecName, type EncodedChunk, type EncoderChoice, type EncoderCommand, type EncoderTask, type ReplyHeader } from './protocol'

export class EncoderBridge {
  choice: EncoderChoice | null = null
  private readonly mailboxes = Array.from({ length: MAILBOX_COUNT }, () => new Mailbox())
  private configuration: Uint8Array | undefined
  private posted = 0
  private received = 0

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
      bridge.send({ type: 'connect', mailboxes: bridge.mailboxes.map((mailbox) => mailbox.buffer) })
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
    const chunks: EncodedChunk[] = []
    while (this.outstanding() === MAILBOX_COUNT || (this.outstanding() > 0 && this.oldest().ready())) {
      chunks.push(...this.receive().chunks)
    }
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

  private outstanding(): number {
    return this.posted - this.received
  }

  private oldest(): Mailbox {
    return this.mailboxes[this.received % MAILBOX_COUNT]!
  }

  private post(task: EncoderTask, transfer: ArrayBufferLike[] = []): void {
    const slot = this.posted % MAILBOX_COUNT
    this.mailboxes[slot]!.clear()
    this.send({ ...task, slot }, transfer)
    this.posted += 1
  }

  private receive(): { header: ReplyHeader; chunks: EncodedChunk[] } {
    const reply = this.oldest().take()
    this.received += 1
    if (reply.header.error !== undefined) throw new Error(reply.header.error)
    if (reply.header.choice) this.choice = reply.header.choice
    if (reply.header.description) this.configuration = new Uint8Array(reply.header.description)
    return reply
  }

  private request(task: EncoderTask): EncodedChunk[] {
    const chunks: EncodedChunk[] = []
    while (this.outstanding() > 0) chunks.push(...this.receive().chunks)
    this.post(task)
    let reply = this.receive()
    chunks.push(...reply.chunks)
    while (reply.header.more) {
      this.post({ type: 'more' })
      reply = this.receive()
      chunks.push(...reply.chunks)
    }
    return chunks
  }
}

// SPDX-License-Identifier: AGPL-3.0-only

import { Mailbox } from './mailbox'
import type { EncoderCommand, EncoderSetup, ReplyHeader } from './protocol'
import { VideoSession } from './videoSession'

let mailbox: Mailbox | null = null
let session: VideoSession | null = null
let setup: EncoderSetup | null = null
let descriptionSent = false

function reply(extra: Partial<ReplyHeader> = {}): void {
  const pending = session?.chunks ?? []
  const header: ReplyHeader = { chunks: [], more: false, ...extra }
  if (session?.description && !descriptionSent) {
    header.description = [...session.description]
    descriptionSent = true
  }
  let room = mailbox?.room(header) ?? 0
  let count = 0
  for (const chunk of pending) {
    const entry = { timestamp: chunk.timestamp, keyframe: chunk.keyframe, length: chunk.data.length }
    room -= entry.length + JSON.stringify(entry).length + 1
    if (room < 0) break
    header.chunks.push(entry)
    count += 1
  }
  if (count === 0 && pending.length > 0) {
    mailbox?.post({ chunks: [], more: false, error: 'An encoded picture is larger than the transfer buffer.' }, [])
    return
  }
  header.more = count < pending.length
  mailbox?.post(header, pending.splice(0, count))
}

function sameSetup(first: EncoderSetup, second: EncoderSetup): boolean {
  return JSON.stringify(first) === JSON.stringify(second)
}

async function run(command: Exclude<EncoderCommand, { type: 'connect' }>): Promise<void> {
  if (command.type === 'configure') {
    const known = setup && session && sameSetup(setup, command.setup) ? session.choice : null
    setup = command.setup
    session?.close()
    descriptionSent = false
    session = known ? VideoSession.reopen(setup, known) : await VideoSession.open(setup)
    reply({ choice: session.choice })
    return
  }
  if (!session || !setup) throw new Error('The video encoder is not configured.')
  if (command.type === 'encode') {
    const { width, height, tenBitInput, pal } = setup
    await session.encode({ width, height, luma: command.luma, chroma: command.chroma, inputTenBit: tenBitInput, pal }, command.timestamp)
  }
  if (command.type === 'finish') await session.flush()
  reply()
}

self.onmessage = (event: MessageEvent<EncoderCommand>) => {
  const command = event.data
  if (command.type === 'connect') {
    mailbox = new Mailbox(command.mailbox)
    self.postMessage('ready')
    return
  }
  run(command).catch((error: unknown) => {
    mailbox?.post({ chunks: [], more: false, error: error instanceof Error ? error.message : String(error) }, [])
  })
}

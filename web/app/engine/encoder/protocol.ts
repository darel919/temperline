// SPDX-License-Identifier: AGPL-3.0-only

export type CodecName = 'hevc10' | 'hevc8' | 'h264'

export type CodecFamily = 'hevc' | 'h264'

export interface EncoderSetup {
  family: CodecFamily
  width: number
  height: number
  tenBitInput: boolean
  frameRate: number
  pal: boolean
  pinned: CodecName | null
}

export interface EncoderChoice {
  codec: CodecName
  tenBit: boolean
  hardware: boolean
}

export interface EncodedChunk {
  data: Uint8Array
  timestamp: number
  keyframe: boolean
}

export type EncoderTask =
  | { type: 'configure'; setup: EncoderSetup }
  | { type: 'encode'; luma: Uint8Array; chroma: Uint8Array; timestamp: number }
  | { type: 'finish' }
  | { type: 'more' }

export type EncoderRequest = EncoderTask & { slot: number }

export type EncoderCommand = EncoderRequest | { type: 'connect'; mailboxes: SharedArrayBuffer[] }

export interface ReplyHeader {
  error?: string
  choice?: EncoderChoice
  description?: number[]
  chunks: { timestamp: number; keyframe: boolean; length: number }[]
  more: boolean
}

export const MAILBOX_COUNT = 4
export const MAILBOX_BYTES = 4 * 1024 * 1024
export const STATE_SLOT = 0
export const HEADER_SLOT = 1
export const PREFIX_BYTES = 8

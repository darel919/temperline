// SPDX-License-Identifier: AGPL-3.0-only

import type { DeviceReport, OutputSettings } from '~/engine/contract'

export type EncoderCodec = DeviceReport['encoders'][number]['codec']

const CODEC_ORDER: Record<OutputSettings['format'], EncoderCodec[]> = {
  hevc: ['hevc10', 'hevc8', 'h264'],
  h264: ['h264'],
}

const CODEC_LABELS: Record<EncoderCodec, string> = {
  hevc10: 'HEVC Main10 (10-bit)',
  hevc8: 'HEVC Main (8-bit)',
  h264: 'H.264',
}

export function codecLabel(codec: EncoderCodec): string {
  return CODEC_LABELS[codec]
}

export function resolveCodec(format: OutputSettings['format'], encoders: DeviceReport['encoders']): EncoderCodec | null {
  const usable = (codec: EncoderCodec) =>
    encoders.some((encoder) => encoder.codec === codec && (encoder.hardware || encoder.software))
  return CODEC_ORDER[format].find(usable) ?? null
}

export function codecNote(format: OutputSettings['format'], codec: EncoderCodec): string | null {
  if (format !== 'hevc' || codec === 'hevc10') return null
  return codec === 'h264'
    ? "HEVC didn't work on this device, so this clip was saved as H.264."
    : "Saved as 8-bit HEVC: this device can't encode 10-bit."
}

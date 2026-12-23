// SPDX-License-Identifier: AGPL-3.0-only

import type { CodecFamily, CodecName, EncoderSetup } from './protocol'

const CODEC_STRINGS: Record<CodecName, string> = {
  hevc10: 'hvc1.2.4.L123.B0',
  hevc8: 'hvc1.1.6.L123.B0',
  h264: 'avc1.64002a',
}

const BITS_PER_PIXEL: Record<CodecFamily, number> = { hevc: 0.12, h264: 0.18 }

export const ACCELERATION: HardwareAcceleration[] = ['prefer-hardware', 'prefer-software']

export function candidates(setup: Pick<EncoderSetup, 'family' | 'tenBitInput' | 'pinned'>): CodecName[] {
  if (setup.pinned) return [setup.pinned]
  if (setup.family === 'h264') return ['h264']
  return setup.tenBitInput ? ['hevc10', 'hevc8', 'h264'] : ['hevc8', 'h264']
}

export function familyOf(codec: CodecName): CodecFamily {
  return codec === 'h264' ? 'h264' : 'hevc'
}

export function encoderConfig(
  codec: CodecName,
  setup: Pick<EncoderSetup, 'width' | 'height' | 'frameRate'>,
  hardwareAcceleration: HardwareAcceleration,
): VideoEncoderConfig {
  const family = familyOf(codec)
  const format = family === 'h264' ? { avc: { format: 'avc' as const } } : { hevc: { format: 'hevc' } }
  return {
    codec: CODEC_STRINGS[codec],
    width: setup.width,
    height: setup.height,
    framerate: setup.frameRate,
    bitrate: Math.round(setup.width * setup.height * setup.frameRate * BITS_PER_PIXEL[family]),
    hardwareAcceleration,
    latencyMode: 'quality',
    ...format,
  }
}

export async function isSupported(config: VideoEncoderConfig): Promise<boolean> {
  const answer = await VideoEncoder.isConfigSupported(config).catch(() => null)
  return answer?.supported === true
}

export async function preferredFamily(format: CodecFamily): Promise<CodecFamily> {
  if (format === 'h264') return 'h264'
  const probe = { width: 1280, height: 720, frameRate: 50 }
  for (const codec of ['hevc10', 'hevc8'] as const) {
    for (const acceleration of ACCELERATION) {
      if (await isSupported(encoderConfig(codec, probe, acceleration))) return 'hevc'
    }
  }
  return 'h264'
}

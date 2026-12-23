// SPDX-License-Identifier: AGPL-3.0-only

import type { DeviceReport } from '~/engine/contract'

type EncoderSupport = DeviceReport['encoders'][number]

const ENCODER_CONFIGS = [
  { codec: 'hevc10', config: 'hvc1.2.4.L120.B0' },
  { codec: 'hevc8', config: 'hvc1.1.6.L120.B0' },
  { codec: 'h264', config: 'avc1.640028' },
] as const

const PROBE_WIDTH = 1280
const PROBE_HEIGHT = 720
const PROBE_FRAMERATE = 50
const PROBE_BITRATE = 8_000_000

async function isSupported(codec: string, hardwareAcceleration: HardwareAcceleration): Promise<boolean> {
  const result = await VideoEncoder.isConfigSupported({
    codec,
    width: PROBE_WIDTH,
    height: PROBE_HEIGHT,
    framerate: PROBE_FRAMERATE,
    bitrate: PROBE_BITRATE,
    hardwareAcceleration,
  }).catch(() => ({ supported: false }))
  return result.supported === true
}

async function probeOne(codec: EncoderSupport['codec'], config: string): Promise<EncoderSupport> {
  const [hardware, software] = await Promise.all([
    isSupported(config, 'prefer-hardware'),
    isSupported(config, 'prefer-software'),
  ])
  return { codec, hardware, software }
}

export async function probeEncoders(): Promise<EncoderSupport[]> {
  if (!('VideoEncoder' in globalThis)) {
    return ENCODER_CONFIGS.map(({ codec }) => ({ codec, hardware: false, software: false }))
  }
  return Promise.all(ENCODER_CONFIGS.map(({ codec, config }) => probeOne(codec, config)))
}

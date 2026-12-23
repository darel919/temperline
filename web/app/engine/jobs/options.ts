// SPDX-License-Identifier: AGPL-3.0-only

import { ClipOptions, OutputOptions } from '../generated/temperline_wasm'
import type { ClipSettings, OutputSettings } from '../contract'
import type { CodecFamily } from '../encoder/protocol'

export function clipOptions(clip: ClipSettings): ClipOptions {
  const options = new ClipOptions(clip.autoColour, clip.remaster, clip.stabilise)
  options.setLook(clip.amount, clip.brightness, clip.contrast, clip.warmth, clip.colour)
  options.setFieldOrder(clip.fieldOrder)
  options.setShape(clip.shape)
  if (clip.trim) options.setTrim(clip.trim.start, clip.trim.end)
  return options
}

export function outputOptions(output: OutputSettings, family: CodecFamily): OutputOptions {
  return new OutputOptions(family === 'hevc', output.size === '720p', output.detail === 'light')
}

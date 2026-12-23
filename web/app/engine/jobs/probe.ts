// SPDX-License-Identifier: AGPL-3.0-only

import type { ClipFacts } from '../contract'
import { sessionFor } from './sessions'

export async function probeFacts(file: File): Promise<ClipFacts> {
  const facts = await sessionFor(file).facts()
  try {
    const codec = facts.audioCodec
    return {
      width: facts.width,
      height: facts.height,
      frameRate: [facts.rateNumerator, facts.rateDenominator],
      durationSeconds: facts.durationSeconds,
      fieldOrder: facts.fieldOrder as ClipFacts['fieldOrder'],
      shape: facts.shape as ClipFacts['shape'],
      audio: codec
        ? { codec: codec as 'ac3' | 'mp2' | 'lpcm', channels: facts.audioChannels, sampleRate: facts.audioSampleRate }
        : null,
      colourChanges: facts.colourChanges,
    }
  } finally {
    facts.free()
  }
}

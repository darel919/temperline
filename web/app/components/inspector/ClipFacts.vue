<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import type { ClipFacts } from '~/engine/contract'
import { formatClock } from '~/clips/clipStatus'

defineProps<{ facts: ClipFacts }>()

const AUDIO_LABELS: Record<'ac3' | 'mp2' | 'lpcm', string> = {
  ac3: 'AC-3',
  mp2: 'MPEG Layer II',
  lpcm: 'LPCM',
}

const FIELD_ORDERS: Record<ClipFacts['fieldOrder'], string> = {
  top: 'Top field first',
  bottom: 'Bottom field first',
  progressive: 'Progressive',
}

function frameRate({ frameRate: [numerator, denominator], fieldOrder }: ClipFacts): string {
  const interlaced = fieldOrder !== 'progressive'
  const rate = Math.round(((numerator * (interlaced ? 2 : 1)) / denominator) * 100) / 100
  return `${rate} ${interlaced ? 'fields' : 'frames'} per second`
}

function audioLabel(audio: NonNullable<ClipFacts['audio']>): string {
  return `${AUDIO_LABELS[audio.codec]} · ${audio.channels} channel${audio.channels === 1 ? '' : 's'} · ${audio.sampleRate / 1000} kHz`
}
</script>

<template>
  <dl class="facts">
    <dt>Field order</dt>
    <dd>{{ FIELD_ORDERS[facts.fieldOrder] }}</dd>
    <dt>Frame rate</dt>
    <dd>{{ frameRate(facts) }}</dd>
    <dt>Shape</dt>
    <dd>{{ facts.shape }}</dd>
    <dt>Picture</dt>
    <dd>{{ facts.width }} × {{ facts.height }}</dd>
    <dt>Duration</dt>
    <dd>{{ formatClock(facts.durationSeconds) }}</dd>
    <dt>Audio</dt>
    <dd>{{ facts.audio ? audioLabel(facts.audio) : 'No audio' }}</dd>
  </dl>
</template>

<style scoped>
.facts {
  display: grid;
  grid-template-columns: max-content minmax(0, 1fr);
  gap: 0.35rem 1rem;
  margin: 0;
  font-size: 0.95rem;
}

.facts dt {
  color: var(--text-muted);
}

.facts dd {
  margin: 0;
  overflow-wrap: anywhere;
}
</style>

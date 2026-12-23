<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { computed } from 'vue'
import type { ClipSettings } from '~/engine/contract'
import { formatClock } from '~/clips/clipStatus'

const props = defineProps<{
  durationSeconds: number
  frameRate: [number, number]
  trim: ClipSettings['trim']
}>()

const emit = defineEmits<{ change: [trim: ClipSettings['trim']] }>()

const frameSeconds = computed(() => props.frameRate[1] / props.frameRate[0])
const lastFrame = computed(() => Math.max(1, Math.floor(props.durationSeconds / frameSeconds.value)))
const startFrame = computed(() => (props.trim ? Math.round(props.trim.start / frameSeconds.value) : 0))
const endFrame = computed(() => (props.trim ? Math.round(props.trim.end / frameSeconds.value) : lastFrame.value))

function update(start: number, end: number): void {
  const from = Math.min(start, end - 1)
  const to = Math.max(end, from + 1)
  if (from === 0 && to >= lastFrame.value) emit('change', null)
  else emit('change', { start: from * frameSeconds.value, end: Math.min(to, lastFrame.value) * frameSeconds.value })
}

function onStart(event: Event): void {
  update(Number((event.target as HTMLInputElement).value), endFrame.value)
}

function onEnd(event: Event): void {
  update(startFrame.value, Number((event.target as HTMLInputElement).value))
}
</script>

<template>
  <div class="trim">
    <label class="trim__row">
      <span>In {{ formatClock(startFrame * frameSeconds) }}</span>
      <input type="range" min="0" :max="lastFrame" step="1" :value="startFrame" @input="onStart" />
    </label>
    <label class="trim__row">
      <span>Out {{ formatClock(endFrame * frameSeconds) }}</span>
      <input type="range" min="0" :max="lastFrame" step="1" :value="endFrame" @input="onEnd" />
    </label>
    <button v-if="trim" type="button" class="btn" @click="emit('change', null)">Use the whole clip</button>
  </div>
</template>

<style scoped>
.trim {
  display: grid;
  gap: 0.5rem;
}

.trim__row {
  display: grid;
  gap: 0.2rem;
  font-variant-numeric: tabular-nums;
}

.trim__row input {
  width: 100%;
  height: var(--target);
  margin: 0;
  accent-color: var(--accent);
}
</style>

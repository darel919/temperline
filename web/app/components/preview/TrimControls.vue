<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { computed } from 'vue'
import type { ClipSettings } from '~/engine/contract'
import { formatClock } from '~/clips/clipStatus'

const props = defineProps<{
  durationSeconds: number
  frameRate: [number, number]
  trim: ClipSettings['trim']
  disabled: boolean
}>()

const emit = defineEmits<{ change: [trim: ClipSettings['trim']] }>()

const frameSeconds = computed(() => props.frameRate[1] / props.frameRate[0])
const lastFrame = computed(() => Math.max(1, Math.floor(props.durationSeconds / frameSeconds.value)))
const startFrame = computed(() => (props.trim ? Math.round(props.trim.start / frameSeconds.value) : 0))
const endFrame = computed(() => (props.trim ? Math.round(props.trim.end / frameSeconds.value) : lastFrame.value))
const kept = computed(() => ({
  left: `${(startFrame.value / lastFrame.value) * 100}%`,
  right: `${100 - (endFrame.value / lastFrame.value) * 100}%`,
}))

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
  <div class="trim" role="group" aria-label="Trim">
    <span class="trim__time">In {{ formatClock(startFrame * frameSeconds) }}</span>
    <div class="trim__track">
      <span class="trim__kept" :style="kept" />
      <input
        type="range"
        min="0"
        :max="lastFrame"
        step="1"
        aria-label="Trim start"
        :value="startFrame"
        :aria-valuetext="formatClock(startFrame * frameSeconds)"
        :disabled="disabled"
        @input="onStart"
      />
      <input
        type="range"
        min="0"
        :max="lastFrame"
        step="1"
        aria-label="Trim end"
        :value="endFrame"
        :aria-valuetext="formatClock(endFrame * frameSeconds)"
        :disabled="disabled"
        @input="onEnd"
      />
    </div>
    <span class="trim__time">Out {{ formatClock(endFrame * frameSeconds) }}</span>
    <button type="button" class="trim__reset" :disabled="disabled || !trim" @click="emit('change', null)">Whole clip</button>
  </div>
</template>

<style scoped>
.trim {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) auto auto;
  align-items: center;
  gap: 0.6rem;
}

.trim__time {
  font-size: 0.8rem;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.trim__track {
  position: relative;
  height: var(--target);
  margin-inline: 0.5rem;
}

.trim__track::before,
.trim__kept {
  content: '';
  position: absolute;
  top: 50%;
  height: 0.4rem;
  border-radius: 999px;
  transform: translateY(-50%);
}

.trim__track::before {
  right: 0;
  left: 0;
  background: repeating-linear-gradient(90deg, #3a3e44 0 3px, transparent 3px 7px);
}

.trim__kept {
  background: #f0b04c;
}

.trim__track input {
  position: absolute;
  top: 0;
  left: -0.5rem;
  width: calc(100% + 1rem);
  height: 100%;
  margin: 0;
  appearance: none;
  background: none;
  pointer-events: none;
}

.trim__track input::-webkit-slider-thumb {
  width: 1rem;
  height: var(--target);
  appearance: none;
  border: 5px solid transparent;
  border-inline-width: 0.3rem;
  border-radius: 0.4rem;
  background: #fff padding-box;
  pointer-events: auto;
  cursor: ew-resize;
}

.trim__track input::-moz-range-thumb {
  width: 0.4rem;
  height: 1.75rem;
  border: 0;
  border-radius: 0.2rem;
  background: #fff;
  pointer-events: auto;
  cursor: ew-resize;
}

.trim__track input:focus-visible {
  outline: 2px solid #f0b04c;
}

.trim__track input:disabled {
  opacity: 0.4;
}

.trim__reset {
  min-height: var(--target);
  padding: 0 0.5rem;
  border: 0;
  background: none;
  color: var(--stage-text);
  font: inherit;
  font-size: 0.8rem;
  text-decoration: underline;
  white-space: nowrap;
  cursor: pointer;
}

.trim__reset:disabled {
  visibility: hidden;
}

@media (max-width: 599px) {
  .trim {
    grid-template-columns: 1fr auto 1fr;
    grid-template-areas:
      'track track track'
      'in reset out';
    row-gap: 0;
  }

  .trim__track {
    grid-area: track;
  }

  .trim__time:first-child {
    grid-area: in;
  }

  .trim__time {
    grid-area: out;
    justify-self: end;
  }

  .trim__time:first-child {
    justify-self: start;
  }

  .trim__reset {
    grid-area: reset;
  }
}
</style>

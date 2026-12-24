<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { computed, useTemplateRef, watchEffect } from 'vue'
import type { ClipItem } from '~/clips/clipItem'
import { isBusy } from '~/clips/clipItem'
import { formatClock, progressSummary, statusLabel } from '~/clips/clipStatus'
import AppIcon from '~/components/common/AppIcon.vue'
import ProgressLines from '~/components/common/ProgressLines.vue'
import { percentOf } from '~/components/queue/percent'
import { useThumbnails } from '~/thumbnails/useThumbnails'

const props = defineProps<{
  item: ClipItem
  selected: boolean
  first: boolean
  last: boolean
  lifted: boolean
  marker: 'before' | 'after' | null
}>()

const emit = defineEmits<{
  select: []
  move: [offset: -1 | 1]
  grab: [event: PointerEvent]
  retry: []
  remove: []
}>()

const thumbnails = useThumbnails()
const canvas = useTemplateRef<HTMLCanvasElement>('canvas')

watchEffect(
  () => {
    const bitmap = thumbnails.get(props.item.id)
    const element = canvas.value
    if (!bitmap || !element) return
    element.width = bitmap.width
    element.height = bitmap.height
    element.getContext('2d')?.drawImage(bitmap, 0, 0)
  },
  { flush: 'post' },
)

function formatSize(bytes: number): string {
  return bytes < 1024 ** 3 ? `${Math.max(1, Math.round(bytes / 1024 ** 2))} MB` : `${(bytes / 1024 ** 3).toFixed(2)} GB`
}

const facts = computed(() => {
  const clip = props.item.facts
  if (!clip) return formatSize(props.item.file.size)
  return `${formatClock(clip.durationSeconds)} · ${clip.width}×${clip.height} · ${formatSize(props.item.file.size)}`
})

const percent = computed(() => percentOf(props.item.progress))
const running = computed(() => props.item.status === 'converting' || props.item.status === 'paused')
const statusText = computed(() => {
  const label = statusLabel(props.item.status)
  return running.value ? `${label} ${percent.value}%` : label
})
const busy = computed(() => isBusy(props.item))
const failed = computed(() => props.item.status === 'failed' || props.item.status === 'unreadable')
const retriable = computed(() => props.item.status === 'failed' || props.item.status === 'cancelled')

function onGripKey(event: KeyboardEvent): void {
  const offset = event.key === 'ArrowUp' ? -1 : event.key === 'ArrowDown' ? 1 : 0
  if (offset === 0) return
  event.preventDefault()
  if (!busy.value) emit('move', offset)
}
</script>

<template>
  <li class="card" :class="{ 'card--selected': selected, 'card--lifted': lifted }" :data-marker="marker">
    <button type="button" class="card__select" :aria-pressed="selected" @click="emit('select')">
      <span class="card__thumb" :class="{ 'card__thumb--busy': item.status === 'reading' }">
        <canvas v-if="thumbnails.get(item.id)" ref="canvas" aria-hidden="true" />
      </span>
      <span class="card__text">
        <span class="card__name">{{ item.file.name }}</span>
        <span class="card__meta muted">{{ facts }}</span>
        <span class="card__status" :class="{ 'card__status--done': item.status === 'done', 'card__status--failed': failed }">
          <AppIcon v-if="item.status === 'done'" name="check" />
          <AppIcon v-else-if="failed" name="alert" />
          {{ statusText }}
        </span>
      </span>
    </button>
    <ProgressLines
      v-if="running"
      :percent="percent"
      :paused="item.status === 'paused'"
      :label="`${item.file.name} progress`"
    />
    <p v-if="item.progress && item.status === 'converting'" class="card__message muted">{{ progressSummary(item.progress) }}</p>
    <div class="card__actions">
      <button
        type="button"
        class="btn btn--quiet btn--icon grip"
        :disabled="busy"
        :aria-label="`Reorder ${item.file.name}. Use the up and down arrow keys.`"
        @pointerdown="(event) => emit('grab', event)"
        @keydown="onGripKey"
      >
        <AppIcon name="grip" />
      </button>
      <button v-if="retriable" type="button" class="btn" @click="emit('retry')">Try again</button>
      <span class="card__spacer" />
      <template v-if="selected">
        <button
          type="button"
          class="btn btn--quiet btn--icon"
          :disabled="first || busy"
          :aria-label="`Move ${item.file.name} up`"
          @click="emit('move', -1)"
        >
          <AppIcon name="up" />
        </button>
        <button
          type="button"
          class="btn btn--quiet btn--icon"
          :disabled="last || busy"
          :aria-label="`Move ${item.file.name} down`"
          @click="emit('move', 1)"
        >
          <AppIcon name="down" />
        </button>
      </template>
      <button
        type="button"
        class="btn btn--quiet btn--icon"
        :disabled="busy"
        :aria-label="`Remove ${item.file.name}`"
        @click="emit('remove')"
      >
        <AppIcon name="close" />
      </button>
    </div>
  </li>
</template>

<style scoped>
.card {
  position: relative;
  display: grid;
  gap: 0.35rem;
  padding: 0.4rem;
  border: 1px solid var(--border);
  border-radius: var(--radius-large);
  background: var(--surface);
}

.card--selected {
  border-color: var(--fill);
  box-shadow: 0 0 0 1px var(--fill);
}

.card--lifted {
  opacity: 0.55;
}

.card[data-marker]::after {
  content: '';
  position: absolute;
  right: 0;
  left: 0;
  height: 3px;
  border-radius: 2px;
  background: var(--fill);
}

.card[data-marker='before']::after {
  top: -0.4rem;
}

.card[data-marker='after']::after {
  bottom: -0.4rem;
}

.card__select {
  container-type: inline-size;
  display: flex;
  align-items: flex-start;
  gap: 0.7rem;
  min-width: 0;
  padding: 0.2rem;
  border: 0;
  border-radius: var(--radius);
  background: none;
  color: inherit;
  font: inherit;
  text-align: left;
  cursor: pointer;
}

.card__thumb {
  flex: none;
  width: 5.5rem;
  aspect-ratio: 4 / 3;
  overflow: hidden;
  border-radius: 0.4rem;
  background: repeating-linear-gradient(#1b1d20 0 2px, #101113 2px 4px);
}

.card__thumb canvas {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.card__thumb--busy {
  animation: pulse 1.2s ease-in-out infinite alternate;
}

@keyframes pulse {
  to {
    opacity: 0.45;
  }
}

.card__thumb {
  width: min(5.5rem, 32cqi);
}

.card__text {
  display: grid;
  gap: 0.1rem;
  min-width: 0;
}

.card__name {
  font-weight: 650;
  overflow-wrap: anywhere;
}

.card__meta {
  font-size: 0.75rem;
}

.card__status {
  display: flex;
  align-items: center;
  gap: 0.25rem;
  color: var(--text-muted);
  font-size: 0.8rem;
  font-weight: 650;
}

.card__status--done {
  color: var(--ok);
}

.card__status--failed {
  color: var(--danger);
}

.card__message {
  padding: 0 0.25rem;
  font-size: 0.8125rem;
  overflow-wrap: anywhere;
}

.card__actions {
  display: flex;
  align-items: center;
}

.card__spacer {
  flex: 1;
}

.grip {
  cursor: grab;
  touch-action: none;
  -webkit-user-select: none;
  user-select: none;
}

.grip:active {
  cursor: grabbing;
}
</style>

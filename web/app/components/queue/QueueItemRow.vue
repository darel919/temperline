<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { computed } from 'vue'
import type { ClipItem } from '~/clips/clipItem'
import { isBusy } from '~/clips/clipItem'
import { formatClock, progressSummary, statusLabel } from '~/clips/clipStatus'

function formatSize(bytes: number): string {
  return bytes < 1024 ** 3 ? `${Math.max(1, Math.round(bytes / 1024 ** 2))} MB` : `${(bytes / 1024 ** 3).toFixed(2)} GB`
}

const props = defineProps<{
  item: ClipItem
  selected: boolean
  first: boolean
  last: boolean
}>()

const emit = defineEmits<{
  select: []
  move: [offset: -1 | 1]
  remove: []
}>()

const facts = computed(() => {
  const clip = props.item.facts
  if (!clip) return ''
  return `${clip.width}×${clip.height} · ${formatClock(clip.durationSeconds)} · ${formatSize(props.item.file.size)}`
})

const percent = computed(() => {
  const progress = props.item.progress
  if (!progress || progress.framesTotal === 0) return 0
  return Math.round((progress.framesDone / progress.framesTotal) * 100)
})

const busy = computed(() => isBusy(props.item))
</script>

<template>
  <li class="row" :class="{ 'row--selected': selected }">
    <button type="button" class="row__select" :aria-pressed="selected" @click="emit('select')">
      <span class="row__name">{{ item.file.name }}</span>
      <span v-if="facts || item.status === 'reading'" class="row__meta muted">{{ facts || 'Reading clip' }}</span>
      <span class="row__status">
        <span class="badge">{{ statusLabel(item.status) }}</span>
      </span>
    </button>
    <progress
      v-if="item.status === 'converting' || item.status === 'paused'"
      class="row__progress"
      :value="percent"
      max="100"
    >{{ percent }}%</progress>
    <p v-if="item.progress && item.status === 'converting'" class="row__message muted">{{ progressSummary(item.progress) }}</p>
    <p v-if="item.message" class="row__message">{{ item.message }}</p>
    <div class="row__actions">
      <button type="button" class="btn" :disabled="first || busy" :aria-label="`Move ${item.file.name} up`" @click="emit('move', -1)">Up</button>
      <button type="button" class="btn" :disabled="last || busy" :aria-label="`Move ${item.file.name} down`" @click="emit('move', 1)">Down</button>
      <button type="button" class="btn" :disabled="busy" :aria-label="`Remove ${item.file.name}`" @click="emit('remove')">Remove</button>
    </div>
  </li>
</template>

<style scoped>
.row {
  display: grid;
  gap: 0.4rem;
  padding: 0.6rem;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--surface);
}

.row--selected {
  border-color: var(--accent);
  box-shadow: inset 4px 0 0 var(--accent);
}

.row__select {
  display: grid;
  gap: 0.2rem;
  min-height: var(--target);
  padding: 0.25rem 0.3rem;
  border: 0;
  background: none;
  color: inherit;
  font: inherit;
  text-align: left;
  cursor: pointer;
}

.row__name {
  font-weight: 600;
  overflow-wrap: anywhere;
}

.row__meta {
  font-size: 0.85rem;
}

.row__status {
  justify-self: start;
}

.row__progress {
  width: 100%;
  height: 0.6rem;
  accent-color: var(--accent);
}

.row__message {
  font-size: 0.875rem;
  overflow-wrap: anywhere;
}

.row__actions {
  display: flex;
  flex-wrap: wrap;
  gap: 0.35rem;
}

.row__actions .btn {
  min-height: var(--target);
  padding: 0.35rem 0.6rem;
  font-size: 0.9rem;
}
</style>

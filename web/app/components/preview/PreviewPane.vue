<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { computed } from 'vue'
import PreviewCompare from '~/components/preview/PreviewCompare.vue'
import { formatClock } from '~/clips/clipStatus'
import { useWorkspaceContext } from '~/workspace/context'

const workspace = useWorkspaceContext()
const preview = workspace.preview
const clip = computed(() => workspace.queue.selected.value)

const aspect = computed(() => (clip.value?.facts?.shape === '4:3' ? 4 / 3 : 16 / 9))

const emptyText = computed(() => {
  if (!clip.value) return 'Select a clip in the list to see a before and after preview.'
  if (clip.value.status === 'reading') return 'Reading this clip…'
  if (!clip.value.facts) return "This clip can't be previewed."
  return ''
})

const statusText = computed(() => {
  if (preview.message.value) return preview.message.value
  if (workspace.conversion.running.value) return 'Preview is paused while converting.'
  if (preview.loading.value) return 'Rendering preview…'
  if (preview.reduced.value) return 'Preview reduced'
  return ''
})

function onScrub(event: Event): void {
  const input = event.target instanceof HTMLInputElement ? event.target : null
  if (input) preview.seek(Number(input.value))
}

function togglePlayback(): void {
  if (preview.playing.value) preview.pause()
  else preview.play()
}
</script>

<template>
  <section class="panel preview" aria-labelledby="preview-heading">
    <header class="panel__header">
      <h2 id="preview-heading">Preview</h2>
      <span class="muted preview__status" role="status">{{ statusText }}</span>
    </header>
    <div class="preview__stage">
      <p v-if="emptyText" class="empty muted">{{ emptyText }}</p>
      <PreviewCompare
        v-else
        :before="preview.before.value"
        :after="preview.after.value"
        :aspect="aspect"
      />
    </div>
    <div v-if="clip?.facts" class="preview__controls">
      <button type="button" class="btn" :disabled="workspace.conversion.running.value" @click="togglePlayback">
        {{ preview.playing.value ? 'Pause' : 'Play' }}
      </button>
      <label class="preview__scrub">
        <span class="sr-only">Preview position</span>
        <input
          type="range"
          :min="preview.range.value.start"
          :max="preview.range.value.end"
          :step="preview.frameSeconds.value"
          :value="preview.position.value"
          :aria-valuetext="formatClock(preview.position.value)"
          :disabled="workspace.conversion.running.value"
          @change="onScrub"
        />
      </label>
      <span class="preview__time muted">{{ formatClock(preview.position.value) }} / {{ formatClock(preview.range.value.end) }}</span>
    </div>
  </section>
</template>

<style scoped>
.preview {
  min-width: 0;
  border-right: 1px solid var(--border);
}

.preview__status {
  font-size: 0.875rem;
  text-align: right;
}

.preview__stage {
  flex: 1;
  min-height: 12rem;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 1rem;
  background: var(--bg);
}

.preview__stage > :deep(.compare) {
  max-width: 100%;
  max-height: 100%;
}

.empty {
  max-width: 24rem;
  text-align: center;
}

.preview__controls {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  padding: 0.6rem 0.9rem;
  border-top: 1px solid var(--border);
}

.preview__scrub {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  min-height: var(--target);
}

.preview__scrub input {
  width: 100%;
  height: var(--target);
  margin: 0;
  accent-color: var(--accent);
}

.preview__time {
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}
</style>

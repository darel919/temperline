<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import AppIcon from '~/components/common/AppIcon.vue'
import TrimControls from '~/components/preview/TrimControls.vue'
import { isBusy } from '~/clips/clipItem'
import { formatClock } from '~/clips/clipStatus'
import type { ClipSettings } from '~/engine/contract'
import { useWorkspaceContext } from '~/workspace/context'

const workspace = useWorkspaceContext()
const preview = workspace.preview
const clip = computed(() => workspace.queue.selected.value)
const running = computed(() => workspace.conversion.running.value)
const scrubbed = ref<number | null>(null)
const shown = computed(() => scrubbed.value ?? preview.position.value)
const prepared = computed(() => {
  const fraction = preview.preparing.value
  const duration = clip.value?.facts?.durationSeconds
  const { start, end } = preview.range.value
  if (fraction === null || !duration || end <= start) return null
  return Math.min(1, Math.max(0, (fraction * duration - start) / (end - start)))
})

watch(preview.position, () => {
  scrubbed.value = null
})

function onScrub(event: Event): void {
  scrubbed.value = Number((event.target as HTMLInputElement).value)
  preview.peek(scrubbed.value)
}

function onSeek(event: Event): void {
  preview.seek(Number((event.target as HTMLInputElement).value))
  scrubbed.value = null
}

function togglePlayback(): void {
  if (preview.playing.value) preview.pause()
  else preview.play()
}

function patchTrim(trim: ClipSettings['trim']): void {
  if (clip.value) workspace.queue.patchSettings(clip.value.id, { trim })
}
</script>

<template>
  <div v-if="clip?.facts" class="transport">
    <div class="transport__row">
      <button
        type="button"
        class="play"
        :disabled="running"
        :aria-label="preview.playing.value ? 'Pause preview' : 'Play preview'"
        @click="togglePlayback"
      >
        <AppIcon :name="preview.playing.value ? 'pause' : 'play'" />
      </button>
      <span class="seek">
        <input
          class="scrub"
          type="range"
          aria-label="Preview position"
          :min="preview.range.value.start"
          :max="preview.range.value.end"
          :step="preview.frameSeconds.value"
          :value="shown"
          :aria-valuetext="formatClock(shown)"
          :disabled="running"
          @input="onScrub"
          @change="onSeek"
        />
        <span
          v-if="prepared !== null"
          class="seek__ready"
          role="progressbar"
          aria-label="Preview prepared"
          aria-valuemin="0"
          aria-valuemax="100"
          :aria-valuenow="Math.floor(prepared * 100)"
          :style="{ '--ready': prepared }"
        />
      </span>
      <span class="transport__time">{{ formatClock(shown) }} / {{ formatClock(preview.range.value.end) }}</span>
    </div>
    <TrimControls
      :duration-seconds="clip.facts.durationSeconds"
      :frame-rate="clip.facts.frameRate"
      :trim="clip.settings.trim"
      :disabled="isBusy(clip)"
      @change="patchTrim"
    />
  </div>
</template>

<style scoped>
.transport {
  display: grid;
  gap: 0.15rem;
  padding: 0.35rem 0.75rem 0.5rem;
  border-top: 1px solid #24272b;
}

.transport__row {
  display: flex;
  align-items: center;
  gap: 0.75rem;
}

.play {
  display: grid;
  flex: none;
  place-items: center;
  width: var(--target);
  height: var(--target);
  border: 0;
  border-radius: 50%;
  background: #eeece8;
  color: #111214;
  cursor: pointer;
}

.play:disabled {
  opacity: 0.4;
  cursor: default;
}

.seek {
  position: relative;
  display: flex;
  flex: 1;
  min-width: 0;
}

.seek__ready {
  position: absolute;
  bottom: 0.45rem;
  left: 0;
  width: calc(var(--ready) * 100%);
  height: 0.2rem;
  border-radius: 999px;
  background: var(--stage-text);
  pointer-events: none;
}

.scrub {
  flex: 1;
  min-width: 0;
  height: var(--target);
  margin: 0;
  accent-color: #f0b04c;
}

.transport__time {
  font-size: 0.8rem;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}
</style>

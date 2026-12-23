<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { computed } from 'vue'
import FolderPicker from '~/components/convert/FolderPicker.vue'
import { codecLabel, resolveCodec } from '~/device/codec'
import { useWorkspaceContext } from '~/workspace/context'

const workspace = useWorkspaceContext()
const output = computed(() => workspace.settings.value.output)
const readyCount = computed(() => workspace.queue.clips.value.filter((clip) => clip.status === 'ready').length)
const encodesAs = computed(() => {
  const report = workspace.device.report.value
  if (!report) return 'Checking this device'
  const codec = resolveCodec(output.value.format, report.encoders)
  return codec ? `Encodes as ${codecLabel(codec)}` : "This browser can't encode video"
})
const statusText = computed(() => {
  if (!workspace.conversion.running.value) return encodesAs.value
  return workspace.conversion.paused.value ? 'Paused' : 'Converting'
})
const convertLabel = computed(() => {
  if (readyCount.value === 0) return 'Convert'
  return `Convert ${readyCount.value} clip${readyCount.value === 1 ? '' : 's'}`
})

function onFormat(event: Event): void {
  const value = (event.target as HTMLSelectElement).value
  if (value === 'hevc' || value === 'h264') output.value.format = value
}

function onSize(event: Event): void {
  const value = (event.target as HTMLSelectElement).value
  if (value === '720p' || value === 'original') output.value.size = value
}

function onDestination(event: Event): void {
  const value = (event.target as HTMLSelectElement).value
  if (value === 'folder' || value === 'download') workspace.settings.value.destination = value
}

</script>

<template>
  <footer class="convert-bar">
    <div class="convert-bar__group">
      <label class="field">
        <span class="field__label">Format</span>
        <select class="control" :value="output.format" @change="onFormat">
          <option value="hevc">HEVC (.mp4)</option>
          <option value="h264">H.264 (.mp4)</option>
        </select>
      </label>
      <label class="field">
        <span class="field__label">Size</span>
        <select class="control" :value="output.size" @change="onSize">
          <option value="720p">720p</option>
          <option value="original">Original</option>
        </select>
      </label>
      <label class="field">
        <span class="field__label">Output</span>
        <select class="control" :value="workspace.settings.value.destination" @change="onDestination">
          <option value="folder" :disabled="!workspace.folder.supported">Folder</option>
          <option value="download">Download</option>
        </select>
      </label>
      <div v-if="workspace.conversion.destination.value === 'folder'" class="convert-bar__folder">
        <FolderPicker />
      </div>
    </div>
    <div class="convert-bar__group convert-bar__actions">
      <p class="convert-bar__status muted" role="status">{{ statusText }}</p>
      <p v-if="workspace.hot.value" class="convert-bar__hot" role="alert">This device is running hot. Conversion may slow down.</p>
      <button
        v-if="workspace.conversion.running.value"
        type="button"
        class="btn"
        @click="workspace.conversion.togglePause"
      >
        {{ workspace.conversion.paused.value ? 'Resume' : 'Pause' }}
      </button>
      <button v-if="workspace.conversion.running.value" type="button" class="btn" @click="workspace.conversion.stop">
        Stop
      </button>
      <button
        v-else
        type="button"
        class="btn btn--primary"
        :disabled="readyCount === 0 || workspace.benchmark.running.value"
        @click="workspace.conversion.start"
      >
        {{ convertLabel }}
      </button>
    </div>
  </footer>
</template>

<style scoped>
.convert-bar {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  justify-content: space-between;
  gap: 0.75rem 1.25rem;
  padding: 0.6rem 0.9rem calc(0.6rem + env(safe-area-inset-bottom));
  border-top: 1px solid var(--border);
  background: var(--surface);
}

.convert-bar__group {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  gap: 0.6rem;
}

.convert-bar__folder {
  min-width: 14rem;
  max-width: 22rem;
}

.convert-bar__actions {
  justify-content: flex-end;
}

.convert-bar__status {
  max-width: 16rem;
  font-size: 0.9rem;
}

.convert-bar__hot {
  max-width: 16rem;
  font-size: 0.9rem;
  font-weight: 600;
  color: var(--warning);
}

.field {
  display: grid;
  gap: 0.25rem;
}

.field__label {
  font-size: 0.8rem;
  font-weight: 600;
  color: var(--text-muted);
}

.control {
  min-height: var(--target);
  min-width: 9rem;
  padding: 0.4rem 0.6rem;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--surface);
  color: var(--text);
  font: inherit;
}
</style>

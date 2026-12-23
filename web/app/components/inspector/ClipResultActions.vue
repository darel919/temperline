<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import type { ClipItem } from '~/clips/clipItem'

defineProps<{
  clip: ClipItem
  busy: boolean
  folderOutput: boolean
}>()

const emit = defineEmits<{
  downloadResult: []
  downloadReport: []
  retry: []
}>()
</script>

<template>
  <div class="results">
    <p v-if="clip.result && folderOutput" class="muted">Saved as {{ clip.result.savedName }} in your output folder.</p>
    <p v-else-if="clip.result" class="muted">Ready as {{ clip.result.savedName }}.</p>
    <div class="results__actions">
      <button v-if="clip.result?.opfsPath" type="button" class="btn" :disabled="busy" @click="emit('downloadResult')">
        Download again
      </button>
      <button v-if="clip.result" type="button" class="btn" @click="emit('downloadReport')">Download report (JSON)</button>
      <button
        v-if="clip.status === 'failed' || clip.status === 'cancelled'"
        type="button"
        class="btn"
        :disabled="busy"
        @click="emit('retry')"
      >
        Try again
      </button>
    </div>
  </div>
</template>

<style scoped>
.results {
  display: grid;
  gap: 0.6rem;
}

.results__actions {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem;
}
</style>

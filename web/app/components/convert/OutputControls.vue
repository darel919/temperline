<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { computed } from 'vue'
import FolderPicker from '~/components/convert/FolderPicker.vue'
import SegmentedControl from '~/components/common/SegmentedControl.vue'
import { useWorkspaceContext } from '~/workspace/context'

defineProps<{ stacked?: boolean }>()

const workspace = useWorkspaceContext()
const output = computed(() => workspace.settings.value.output)
const destinations = computed(() => [
  { value: 'folder' as const, label: 'Folder', disabled: !workspace.folder.supported },
  { value: 'download' as const, label: 'Download' },
])
</script>

<template>
  <div class="output" :class="{ 'output--stacked': stacked }">
    <SegmentedControl
      v-model="output.format"
      legend="Format (.mp4)"
      :options="[{ value: 'hevc', label: 'HEVC' }, { value: 'h264', label: 'H.264' }]"
    />
    <SegmentedControl
      v-model="output.size"
      legend="Size"
      :options="[{ value: '720p', label: '720p' }, { value: 'original', label: 'Original' }]"
    />
    <SegmentedControl
      :model-value="workspace.conversion.destination.value"
      legend="Save to"
      :options="destinations"
      @update:model-value="(value) => (workspace.settings.value.destination = value)"
    />
    <FolderPicker v-if="workspace.conversion.destination.value === 'folder' || (stacked && !workspace.folder.supported)" />
  </div>
</template>

<style scoped>
.output {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  gap: 0.5rem 1rem;
}

.output--stacked {
  display: grid;
  align-items: stretch;
  gap: 1.25rem;
}
</style>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import AppDialog from '~/components/common/AppDialog.vue'
import SegmentedControl from '~/components/common/SegmentedControl.vue'
import SwitchField from '~/components/common/SwitchField.vue'
import { useWorkspaceContext } from '~/workspace/context'

const workspace = useWorkspaceContext()

function closePanel(): void {
  workspace.settingsOpen.value = false
}
</script>

<template>
  <AppDialog :open="workspace.settingsOpen.value" title="Settings" @close="closePanel">
    <SegmentedControl
      v-model="workspace.settings.value.output.detail"
      legend="Detail"
      :options="[{ value: 'off', label: 'Off' }, { value: 'light', label: 'Light' }]"
    />
    <SwitchField
      v-model="workspace.settings.value.output.keepAwake"
      label="Keep the screen awake"
      description="Holds a screen wake lock while a conversion runs and the tab is visible."
    />
    <SwitchField
      v-model="workspace.settings.value.fullQualityPreview"
      label="Full-quality preview"
      description="Off renders previews at source size with single-field deinterlacing. Export is always full quality."
    />
    <div class="dialog-actions">
      <button type="button" class="btn btn--primary" data-autofocus @click="closePanel">Done</button>
    </div>
  </AppDialog>
</template>

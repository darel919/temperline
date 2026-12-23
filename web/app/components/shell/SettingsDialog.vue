<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import AppDialog from '~/components/common/AppDialog.vue'
import SwitchField from '~/components/common/SwitchField.vue'
import { useWorkspaceContext } from '~/workspace/context'

const workspace = useWorkspaceContext()

function closePanel(): void {
  workspace.settingsOpen.value = false
}
</script>

<template>
  <AppDialog :open="workspace.settingsOpen.value" title="Settings" @close="closePanel">
    <fieldset class="group">
      <legend>Detail</legend>
      <label class="choice">
        <input v-model="workspace.settings.value.output.detail" type="radio" value="off" />
        <span>Off</span>
      </label>
      <label class="choice">
        <input v-model="workspace.settings.value.output.detail" type="radio" value="light" />
        <span>Light</span>
      </label>
    </fieldset>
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
    <div class="actions">
      <button type="button" class="btn btn--primary" data-autofocus @click="closePanel">Done</button>
    </div>
  </AppDialog>
</template>

<style scoped>
.group {
  display: grid;
  gap: 0.25rem;
  margin: 0;
  padding: 0;
  border: 0;
}

.group legend {
  padding: 0;
  margin-bottom: 0.35rem;
  font-weight: 650;
}

.choice {
  display: flex;
  align-items: center;
  gap: 0.6rem;
  min-height: var(--target);
}

.choice input {
  width: 1.3rem;
  height: 1.3rem;
  margin: 0;
}

.actions {
  display: flex;
  justify-content: flex-end;
}
</style>

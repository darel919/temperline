<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { useWorkspaceContext } from '~/workspace/context'
import { notify } from '~/feedback/notices'
import { messageOf } from '~/feedback/messageOf'

const { folder } = useWorkspaceContext()

async function choose(): Promise<void> {
  try {
    await folder.choose()
  } catch (error) {
    notify(`The folder couldn't be chosen. ${messageOf(error)}`, 'error')
  }
}

async function forget(): Promise<void> {
  try {
    await folder.forget()
  } catch (error) {
    notify(`The folder couldn't be forgotten. ${messageOf(error)}`, 'error')
  }
}
</script>

<template>
  <div class="folder-picker">
    <p v-if="!folder.supported" class="muted">This browser can't pick a folder, so converted files download instead.</p>
    <template v-else>
      <p class="folder-picker__name">
        <span class="muted">Folder:</span>
        {{ folder.name.value ?? 'None chosen' }}
      </p>
      <div class="folder-picker__actions">
        <button type="button" class="btn" @click="choose">
          {{ folder.name.value ? 'Change folder' : 'Choose folder' }}
        </button>
        <button v-if="folder.name.value" type="button" class="btn" @click="forget">Forget folder</button>
      </div>
    </template>
  </div>
</template>

<style scoped>
.folder-picker {
  display: grid;
  gap: 0.5rem;
}

.folder-picker__name {
  overflow-wrap: anywhere;
}

.folder-picker__actions {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem;
}
</style>

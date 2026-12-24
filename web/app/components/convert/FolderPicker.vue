<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { useWorkspaceContext } from '~/workspace/context'
import { notify } from '~/feedback/notices'
import { messageOf } from '~/feedback/messageOf'
import AppIcon from '~/components/common/AppIcon.vue'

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
      <button type="button" class="btn folder-picker__choose" @click="choose">
        <span class="folder-picker__name">{{ folder.name.value ?? 'Choose folder' }}</span>
        <span v-if="folder.name.value" class="sr-only">, change folder</span>
      </button>
      <button
        v-if="folder.name.value"
        type="button"
        class="btn btn--quiet btn--icon"
        aria-label="Forget folder"
        @click="forget"
      >
        <AppIcon name="close" />
      </button>
    </template>
  </div>
</template>

<style scoped>
.folder-picker {
  display: flex;
  align-items: center;
  gap: 0.25rem;
  min-width: 0;
}

.folder-picker__choose {
  min-width: 0;
  max-width: 16rem;
}

.folder-picker__name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>

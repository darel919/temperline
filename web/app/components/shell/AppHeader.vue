<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { useWorkspaceContext } from '~/workspace/context'

const workspace = useWorkspaceContext()
</script>

<template>
  <header class="app-header">
    <div class="app-header__brand">
      <h1>Temperline Web</h1>
      <button
        type="button"
        class="badge tier-badge"
        aria-haspopup="dialog"
        :aria-label="`Device: ${workspace.device.label.value}`"
        @click="workspace.deviceOpen.value = true"
      >
        {{ workspace.device.label.value }}
      </button>
    </div>
    <button type="button" class="link-button privacy" aria-haspopup="dialog" @click="workspace.networkOpen.value = true">
      Your footage stays on this device.
    </button>
    <nav class="app-header__actions" aria-label="App">
      <NuxtLink to="/help" class="btn">Help</NuxtLink>
      <button type="button" class="btn" aria-haspopup="dialog" @click="workspace.settingsOpen.value = true">Settings</button>
    </nav>
  </header>
</template>

<style scoped>
.app-header {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.5rem 1rem;
  padding: 0.4rem 0.9rem;
  border-bottom: 1px solid var(--border);
  background: var(--surface);
}

.app-header__brand {
  display: flex;
  align-items: center;
  gap: 0.6rem;
}

.tier-badge {
  min-height: var(--target);
  cursor: pointer;
  border: 1px solid var(--border);
}

.privacy {
  font-weight: 550;
}

.app-header__actions {
  display: flex;
  gap: 0.4rem;
}

.app-header__actions .btn {
  text-decoration: none;
}
</style>

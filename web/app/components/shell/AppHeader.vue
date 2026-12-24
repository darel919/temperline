<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import AppIcon from '~/components/common/AppIcon.vue'
import NotificationCenter from '~/components/shell/NotificationCenter.vue'
import BrandMark from '~/components/common/BrandMark.vue'
import { useWorkspaceContext } from '~/workspace/context'

const workspace = useWorkspaceContext()
</script>

<template>
  <header class="app-header">
    <NuxtLink to="/" class="app-header__brand">
      <BrandMark />
      <h1>Temperline</h1>
    </NuxtLink>
    <NotificationCenter />
    <nav class="app-header__actions" aria-label="App">
      <button
        type="button"
        class="chip"
        aria-haspopup="dialog"
        :aria-label="`Device: ${workspace.device.label.value}`"
        @click="workspace.deviceOpen.value = true"
      >
        <AppIcon name="chip" class="chip__icon" />
        <span class="chip__text">{{ workspace.device.label.value }}</span>
      </button>
      <NuxtLink to="/help" class="btn btn--quiet btn--icon" aria-label="Help"><AppIcon name="help" /></NuxtLink>
      <button
        type="button"
        class="btn btn--quiet btn--icon"
        aria-haspopup="dialog"
        aria-label="Settings"
        @click="workspace.settingsOpen.value = true"
      >
        <AppIcon name="sliders" />
      </button>
    </nav>
  </header>
</template>

<style scoped>
.app-header {
  display: grid;
  grid-template-columns: 1fr minmax(0, 26rem) 1fr;
  align-items: center;
  gap: 0.5rem;
  padding: 0.25rem 0.5rem 0.25rem 1rem;
  padding-top: max(0.25rem, env(safe-area-inset-top));
  border-bottom: 1px solid var(--border);
  background: var(--surface);
}

.app-header__brand {
  display: flex;
  align-items: center;
  gap: 0.6rem;
  min-height: var(--target);
  color: inherit;
  text-decoration: none;
}

.app-header__actions {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 0.25rem;
  min-width: 0;
}

.chip {
  min-height: var(--target);
  overflow: hidden;
  padding: 0 0.75rem;
  border: 0;
  border-radius: 999px;
  background: none;
  color: var(--text-muted);
  font: inherit;
  font-size: 0.8rem;
  text-overflow: ellipsis;
  white-space: nowrap;
  cursor: pointer;
}

.chip:hover {
  background: var(--surface-raised);
}
.chip__icon {
  display: none;
}

@media (max-width: 899px) {
  .app-header {
    grid-template-columns: auto minmax(0, 1fr) auto;
    padding-left: 0.75rem;
  }

  .chip {
    min-width: var(--target);
    padding: 0;
  }

  .chip__icon {
    display: block;
    margin: auto;
  }

  .chip__text {
    display: none;
  }
}

@media (max-width: 599px) {
  .app-header__brand h1 {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
}
</style>

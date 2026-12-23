<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { onMounted } from 'vue'
import AppHeader from '~/components/shell/AppHeader.vue'
import ToastRegion from '~/components/shell/ToastRegion.vue'
import BlockingNoticeDialog from '~/components/shell/BlockingNoticeDialog.vue'
import SettingsDialog from '~/components/shell/SettingsDialog.vue'
import CpuOnlyDialog from '~/components/device/CpuOnlyDialog.vue'
import DevicePanelDialog from '~/components/device/DevicePanelDialog.vue'
import NetworkLogDialog from '~/components/device/NetworkLogDialog.vue'
import { provideWorkspace } from '~/workspace/context'
import { useWorkspace } from '~/workspace/useWorkspace'
import { startWorkspace } from '~/workspace/startup'

const workspace = useWorkspace()
provideWorkspace(workspace)

onMounted(() => {
  void startWorkspace(workspace)
})
</script>

<template>
  <div class="app">
    <a class="skip-link" href="#main">Skip to content</a>
    <AppHeader />
    <NuxtPage />
    <ToastRegion />
    <BlockingNoticeDialog />
    <CpuOnlyDialog />
    <DevicePanelDialog />
    <NetworkLogDialog />
    <SettingsDialog />
  </div>
</template>

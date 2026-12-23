<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { computed } from 'vue'
import AppDialog from '~/components/common/AppDialog.vue'
import BenchmarkSection from '~/components/device/BenchmarkSection.vue'
import EncoderTable from '~/components/device/EncoderTable.vue'
import FolderPicker from '~/components/convert/FolderPicker.vue'
import { useWorkspaceContext } from '~/workspace/context'
import { browserName } from '~/device/tier'

const workspace = useWorkspaceContext()
const report = computed(() => workspace.device.report.value)
const browser = computed(() => (report.value ? browserName(report.value.userAgent) : ''))
const memory = computed(() => {
  const gigabytes = report.value?.memoryGigabytes
  return gigabytes === null || gigabytes === undefined ? 'Not reported by this browser' : `${gigabytes} GB or more`
})

function yesNo(value: boolean | undefined): string {
  return value ? 'Yes' : 'No'
}

function closePanel(): void {
  workspace.deviceOpen.value = false
}

function showWarningAgain(): void {
  workspace.cpuGate.clearAcknowledgement()
}
</script>

<template>
  <AppDialog :open="workspace.deviceOpen.value" title="Device" @close="closePanel">
    <p v-if="!report" class="muted">Checking this device…</p>
    <template v-else>
      <section class="section">
        <h3>Path</h3>
        <dl class="facts">
          <dt>Tier</dt>
          <dd>{{ workspace.device.label.value }}</dd>
          <dt>Filter path</dt>
          <dd>{{ report.filterPath === 'webgpu' ? 'WebGPU' : report.filterPath === 'webgl2' ? 'WebGL 2' : 'CPU only' }}</dd>
          <dt>Graphics</dt>
          <dd>{{ report.gpuName ?? 'Not reported' }}</dd>
          <dt>Browser</dt>
          <dd>{{ browser }}</dd>
        </dl>
        <details>
          <summary>User agent</summary>
          <p class="user-agent">{{ report.userAgent }}</p>
        </details>
      </section>

      <section class="section">
        <h3>Support checks</h3>
        <dl class="facts">
          <dt>WebGPU adapter</dt>
          <dd>{{ yesNo(report.webgpu) }}</dd>
          <dt>WebGL 2 with float colour buffers</dt>
          <dd>{{ yesNo(report.webgl2) }}</dd>
          <dt>Screen wake lock</dt>
          <dd>{{ yesNo(report.wakeLock) }}</dd>
          <dt>Folder picker</dt>
          <dd>{{ yesNo(report.folderOutput) }}</dd>
          <dt>Cross-origin isolated</dt>
          <dd>{{ yesNo(report.crossOriginIsolated) }}</dd>
        </dl>
        <p v-if="!report.crossOriginIsolated" class="notice-line">
          Not isolated: conversion runs on one thread and is slower.
        </p>
      </section>

      <section class="section">
        <h3>Processor and memory</h3>
        <dl class="facts">
          <dt>Cores</dt>
          <dd>{{ report.cores }}</dd>
          <dt>Memory</dt>
          <dd>{{ memory }}</dd>
        </dl>
      </section>

      <section class="section">
        <h3>Encoders</h3>
        <EncoderTable :encoders="report.encoders" />
      </section>

      <BenchmarkSection />

      <section class="section">
        <h3>Output folder</h3>
        <FolderPicker />
      </section>

      <section v-if="workspace.cpuGate.acknowledged.value" class="section">
        <h3>CPU-only warning</h3>
        <p class="muted">You chose not to see the CPU-only warning on this device.</p>
        <div>
          <button type="button" class="btn" @click="showWarningAgain">Show the warning again</button>
        </div>
      </section>
    </template>

    <div class="actions">
      <button type="button" class="btn btn--primary" data-autofocus @click="closePanel">Close</button>
    </div>
  </AppDialog>
</template>

<style scoped>
.section {
  display: grid;
  gap: 0.6rem;
  padding-top: 0.25rem;
  border-top: 1px solid var(--border);
}

.section h3 {
  font-size: 0.95rem;
  font-weight: 650;
}

.facts {
  display: grid;
  grid-template-columns: max-content minmax(0, 1fr);
  gap: 0.35rem 1rem;
  margin: 0;
}

.facts dt {
  color: var(--text-muted);
}

.facts dd {
  margin: 0;
  overflow-wrap: anywhere;
}

.user-agent {
  margin-top: 0.4rem;
  font-size: 0.8rem;
  overflow-wrap: anywhere;
}

.notice-line {
  color: var(--warning);
  font-weight: 600;
}

.actions {
  display: flex;
  justify-content: flex-end;
}
</style>

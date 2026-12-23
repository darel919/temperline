<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { computed } from 'vue'
import { BENCHMARK_SECONDS } from '~/device/benchmark'
import { codecLabel } from '~/device/codec'
import { useWorkspaceContext } from '~/workspace/context'

const workspace = useWorkspaceContext()
const running = computed(() => workspace.benchmark.running.value)
const blocked = computed(() => running.value || workspace.conversion.running.value)
const summary = computed(() => {
  const report = workspace.benchmark.result.value
  if (!report) return null
  const rate = Math.round(report.frames / report.wallSeconds)
  const multiple = (BENCHMARK_SECONDS / report.wallSeconds).toFixed(1)
  return `${rate} frames per second, ${multiple}× real time, ${codecLabel(report.codec)}`
})
</script>

<template>
  <section class="section">
    <h3>Speed test</h3>
    <p class="muted">Converts a built-in {{ BENCHMARK_SECONDS }}-second test pattern on this device. Nothing is uploaded.</p>
    <div>
      <button type="button" class="btn" :disabled="blocked" @click="workspace.benchmark.run">
        {{ running ? 'Testing…' : `Run ${BENCHMARK_SECONDS}-second test` }}
      </button>
    </div>
    <p v-if="summary" role="status">{{ summary }}</p>
  </section>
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
</style>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import type { DeviceReport } from '~/engine/contract'
import { codecLabel } from '~/device/codec'

defineProps<{ encoders: DeviceReport['encoders'] }>()

function answer(supported: boolean): string {
  return supported ? 'Supported' : 'Not supported'
}
</script>

<template>
  <table class="encoder-table">
    <caption class="muted">What this browser reports for each encoder. It does not say which engine ran the encode.</caption>
    <thead>
      <tr>
        <th scope="col">Encoder</th>
        <th scope="col">Prefer hardware</th>
        <th scope="col">Prefer software</th>
      </tr>
    </thead>
    <tbody>
      <tr v-for="encoder in encoders" :key="encoder.codec">
        <th scope="row">{{ codecLabel(encoder.codec) }}</th>
        <td>{{ answer(encoder.hardware) }}</td>
        <td>{{ answer(encoder.software) }}</td>
      </tr>
    </tbody>
  </table>
</template>

<style scoped>
.encoder-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 0.9rem;
}

.encoder-table caption {
  caption-side: bottom;
  padding-top: 0.5rem;
  text-align: left;
}

.encoder-table th,
.encoder-table td {
  padding: 0.5rem 0.4rem;
  border-bottom: 1px solid var(--border);
  text-align: left;
}
</style>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import AppDialog from '~/components/common/AppDialog.vue'
import { useWorkspaceContext } from '~/workspace/context'
import { useNetworkEntries } from '~/network/networkLog'

const workspace = useWorkspaceContext()
const entries = useNetworkEntries()

function closePanel(): void {
  workspace.networkOpen.value = false
}

function formatBytes(bytes: number): string {
  if (bytes === 0) return 'Cached or not reported'
  return bytes < 1024 ? `${bytes} B` : `${(bytes / 1024).toFixed(1)} KB`
}
</script>

<template>
  <AppDialog :open="workspace.networkOpen.value" title="Network log for this session" @close="closePanel">
    <p>
      Every request this page has made since it loaded. Converting happens on this device, so no footage is part of
      these requests.
    </p>
    <p class="muted">{{ entries.length }} request{{ entries.length === 1 ? '' : 's' }}</p>
    <div class="log" tabindex="0" role="region" aria-label="Requests made by this page">
      <table>
        <thead>
          <tr>
            <th scope="col">Address</th>
            <th scope="col">Type</th>
            <th scope="col">Received</th>
            <th scope="col">Time</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="entry in entries" :key="entry.id">
            <td class="address">{{ entry.url }}</td>
            <td>{{ entry.initiator }}</td>
            <td>{{ formatBytes(entry.bytes) }}</td>
            <td>{{ entry.durationMs }} ms</td>
          </tr>
          <tr v-if="entries.length === 0">
            <td colspan="4" class="muted">No requests yet.</td>
          </tr>
        </tbody>
      </table>
    </div>
    <div class="actions">
      <button type="button" class="btn btn--primary" data-autofocus @click="closePanel">Close</button>
    </div>
  </AppDialog>
</template>

<style scoped>
.log {
  max-height: 45dvh;
  overflow: auto;
  border: 1px solid var(--border);
  border-radius: var(--radius);
}

table {
  width: 100%;
  border-collapse: collapse;
  font-size: 0.85rem;
}

th,
td {
  padding: 0.4rem 0.5rem;
  border-bottom: 1px solid var(--border);
  text-align: left;
  vertical-align: top;
}

.address {
  overflow-wrap: anywhere;
}

.actions {
  display: flex;
  justify-content: flex-end;
}
</style>

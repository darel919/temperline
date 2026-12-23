<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { messageOf } from '~/feedback/messageOf'
import { notify } from '~/feedback/notices'
import type { JobManifest } from '~/jobs/jobManifest'
import { useWorkspaceContext } from '~/workspace/context'

const workspace = useWorkspaceContext()

async function discard(job: JobManifest): Promise<void> {
  try {
    await workspace.jobs.discard(job)
  } catch (error) {
    notify(`The unfinished work couldn't be removed. ${messageOf(error)}`, 'error')
  }
}
</script>

<template>
  <section v-if="workspace.jobs.unfinished.value.length" class="unfinished" aria-labelledby="unfinished-heading">
    <h3 id="unfinished-heading">Unfinished conversions</h3>
    <p class="muted">Choose the same file again to carry on where it stopped.</p>
    <ul>
      <li v-for="job in workspace.jobs.unfinished.value" :key="job.id">
        <span class="unfinished__name">{{ job.file.name }}</span>
        <button type="button" class="btn" :aria-label="`Discard unfinished ${job.file.name}`" @click="discard(job)">
          Discard
        </button>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.unfinished {
  display: grid;
  gap: 0.4rem;
  margin-bottom: 0.75rem;
  padding: 0.7rem;
  border: 1px solid var(--warning);
  border-radius: var(--radius);
}

.unfinished h3 {
  font-size: 0.95rem;
  font-weight: 650;
}

.unfinished ul {
  display: grid;
  gap: 0.35rem;
  margin: 0;
  padding: 0;
  list-style: none;
}

.unfinished li {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.6rem;
}

.unfinished__name {
  overflow-wrap: anywhere;
}
</style>

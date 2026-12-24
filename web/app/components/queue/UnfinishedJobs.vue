<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import AppIcon from '~/components/common/AppIcon.vue'
import { messageOf } from '~/feedback/messageOf'
import { notify } from '~/feedback/notices'
import { useClipIntake } from '~/intake/useClipIntake'
import type { JobManifest } from '~/jobs/jobManifest'
import { useWorkspaceContext } from '~/workspace/context'

const workspace = useWorkspaceContext()
const intake = useClipIntake()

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
        <button type="button" class="btn" :aria-label="`Choose ${job.file.name} to resume`" @click="intake.choose">Resume</button>
        <button
          type="button"
          class="btn btn--quiet btn--icon"
          :aria-label="`Discard unfinished ${job.file.name}`"
          @click="discard(job)"
        >
          <AppIcon name="close" />
        </button>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.unfinished {
  display: grid;
  gap: 0.4rem;
  width: min(48rem, 100%);
  padding: 0.8rem;
  border: 1px solid var(--accent);
  border-radius: var(--radius-large);
  background: var(--surface);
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
  flex-wrap: wrap;
  align-items: center;
  gap: 0.4rem;
}

.unfinished__name {
  flex: 1;
  min-width: 8rem;
  font-weight: 600;
  overflow-wrap: anywhere;
}
</style>

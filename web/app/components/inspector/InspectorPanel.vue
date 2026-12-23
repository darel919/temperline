<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { computed } from 'vue'
import type { ClipSettings } from '~/engine/contract'
import { messageOf } from '~/feedback/messageOf'
import { notify } from '~/feedback/notices'
import ClipFacts from '~/components/inspector/ClipFacts.vue'
import ClipSettingsForm from '~/components/inspector/ClipSettingsForm.vue'
import ClipResultActions from '~/components/inspector/ClipResultActions.vue'
import TrimControls from '~/components/inspector/TrimControls.vue'
import { isBusy } from '~/clips/clipItem'
import { useWorkspaceContext } from '~/workspace/context'
import { SAMPLE_SECONDS } from '~/conversion/conversionSteps'

const workspace = useWorkspaceContext()
const clip = computed(() => workspace.queue.selected.value)
const busy = computed(() => workspace.conversion.running.value)
const canSample = computed(() => clip.value?.status === 'ready' && !busy.value)
const clipLocked = computed(() => (clip.value ? isBusy(clip.value) : false))

function patchSelected(patch: Partial<ClipSettings>): void {
  const current = clip.value
  if (current) workspace.queue.patchSettings(current.id, patch)
}

function reset(): void {
  const current = clip.value
  if (current) workspace.queue.resetSettings(current.id)
}

async function sampleSelected(): Promise<void> {
  const current = clip.value
  if (current) await workspace.conversion.sample(current)
}

async function downloadAgain(): Promise<void> {
  const current = clip.value
  if (!current) return
  try {
    await workspace.conversion.downloadResult(current)
  } catch (error) {
    notify(`The file couldn't be downloaded. ${messageOf(error)}`, 'error')
  }
}

function downloadReport(): void {
  const current = clip.value
  if (current) workspace.conversion.downloadReport(current)
}

function retry(): void {
  const current = clip.value
  if (current) workspace.queue.retry(current.id)
}
</script>

<template>
  <aside class="panel inspector" aria-labelledby="inspector-heading">
    <header class="panel__header">
      <h2 id="inspector-heading">Inspector</h2>
      <button v-if="clip" type="button" class="btn" :disabled="clipLocked" @click="reset">Reset clip settings</button>
    </header>
    <div class="panel__body">
      <p v-if="!clip" class="muted">Select a clip to see its facts and settings.</p>
      <template v-else>
        <section class="section">
          <h3>Clip</h3>
          <p class="clip-name">{{ clip.file.name }}</p>
          <p v-if="clip.message && clip.status === 'unreadable'" class="warning">{{ clip.message }}</p>
          <ClipFacts v-if="clip.facts" :facts="clip.facts" />
          <p v-else-if="clip.status === 'reading'" class="muted">Reading this clip…</p>
        </section>

        <section v-if="clip.facts?.colourChanges.length" class="section">
          <h3>Colour changes</h3>
          <ul class="changes">
            <li v-for="change in clip.facts.colourChanges" :key="change">{{ change }}</li>
          </ul>
        </section>

        <section v-if="clip.facts" class="section">
          <h3>Settings</h3>
          <ClipSettingsForm
            :settings="clip.settings"
            :disabled="clipLocked"
            @patch="(patch) => patchSelected(patch)"
          />
        </section>

        <section v-if="clip.facts" class="section">
          <h3>Trim</h3>
          <TrimControls
            :duration-seconds="clip.facts.durationSeconds"
            :frame-rate="clip.facts.frameRate"
            :trim="clip.settings.trim"
            @change="(trim) => patchSelected({ trim })"
          />
        </section>

        <section v-if="clip.facts" class="section">
          <h3>Sample</h3>
          <p class="muted">Convert the first {{ SAMPLE_SECONDS }} seconds with these settings, then check it before the full clip.</p>
          <button type="button" class="btn" :disabled="!canSample" @click="sampleSelected">
            Convert a {{ SAMPLE_SECONDS }}-second sample
          </button>
        </section>

        <section v-if="clip.result || clip.status === 'failed' || clip.status === 'cancelled'" class="section">
          <h3>Output</h3>
          <ClipResultActions
            :clip="clip"
            :busy="busy"
            :folder-output="workspace.conversion.destination.value === 'folder'"
            @download-result="downloadAgain"
            @download-report="downloadReport"
            @retry="retry"
          />
        </section>
      </template>
    </div>
  </aside>
</template>

<style scoped>
.inspector {
  border-right: 0;
}

.section {
  display: grid;
  gap: 0.6rem;
  padding: 0.9rem 0;
  border-top: 1px solid var(--border);
}

.section:first-child {
  border-top: 0;
  padding-top: 0;
}

.section h3 {
  font-size: 0.95rem;
  font-weight: 650;
}

.clip-name {
  font-weight: 600;
  overflow-wrap: anywhere;
}

.warning {
  color: var(--warning);
  font-weight: 600;
}

.changes {
  margin: 0;
  padding-left: 1.1rem;
  font-size: 0.9rem;
}
</style>

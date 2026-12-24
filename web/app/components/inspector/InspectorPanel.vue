<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { computed } from 'vue'
import type { ClipSettings } from '~/engine/contract'
import ClipFacts from '~/components/inspector/ClipFacts.vue'
import ClipSettingsForm from '~/components/inspector/ClipSettingsForm.vue'
import InfoTip from '~/components/common/InfoTip.vue'
import { isBusy } from '~/clips/clipItem'
import { useWorkspaceContext } from '~/workspace/context'
import { SAMPLE_SECONDS } from '~/conversion/conversionSteps'

const workspace = useWorkspaceContext()
const clip = computed(() => workspace.queue.selected.value)
const busy = computed(() => workspace.conversion.running.value)
const canSample = computed(() => clip.value?.status === 'ready' && !busy.value)
const clipLocked = computed(() => (clip.value ? isBusy(clip.value) : false))
const slowPreview = computed(() => workspace.device.report.value?.filterPath === 'cpu')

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

</script>

<template>
  <aside class="inspector" aria-labelledby="inspector-heading">
    <p v-if="!clip" class="muted">Select a clip to adjust it.</p>
    <template v-else>
      <header class="inspector__title">
        <h2 id="inspector-heading">{{ clip.file.name }}</h2>
        <p v-if="clip.facts" class="muted">{{ clip.facts.width }}×{{ clip.facts.height }} · {{ clip.facts.shape }}</p>
      </header>
      <p v-if="clip.status === 'reading'" class="muted">Reading this clip…</p>

      <template v-if="clip.facts">
        <ClipSettingsForm
          :settings="clip.settings"
          :changes="clip.facts.colourChanges"
          :detected="clip.facts.fieldOrder"
          :disabled="clipLocked"
          @patch="(patch) => patchSelected(patch)"
        />
        <div v-if="slowPreview" class="inspector__sample">
          <button type="button" class="btn" :disabled="!canSample" @click="sampleSelected">
            Convert a {{ SAMPLE_SECONDS }}-second sample
          </button>
          <InfoTip
            about="the sample"
            text="Previews are slow on this device. Convert a short sample to check these settings before the whole clip."
          />
        </div>
        <details class="inspector__details">
          <summary>Clip details</summary>
          <ClipFacts :facts="clip.facts" />
        </details>
        <button type="button" class="btn btn--quiet" :disabled="clipLocked" @click="reset">Reset clip settings</button>
      </template>
    </template>
  </aside>
</template>

<style scoped>
.inspector {
  display: grid;
  align-content: start;
  gap: 1.25rem;
  padding: 1rem;
}

.inspector__title {
  display: grid;
  gap: 0.15rem;
}

.inspector h2 {
  font-size: 1.05rem;
  overflow-wrap: anywhere;
}

.inspector__title p {
  font-size: 0.8125rem;
}

.inspector__sample {
  display: flex;
  align-items: center;
  gap: 0.25rem;
}

.inspector__sample .btn {
  flex: 1;
}

.inspector__details {
  border-bottom: 1px solid var(--border);
}

.inspector__details summary {
  display: flex;
  align-items: center;
  justify-content: space-between;
  min-height: var(--target);
  font-weight: 650;
  cursor: pointer;
}

.inspector__details summary::after {
  content: '+';
  font-size: 1.25rem;
}

.inspector__details[open] summary::after {
  content: '−';
}

.inspector__details[open] {
  padding-bottom: 0.75rem;
}
</style>

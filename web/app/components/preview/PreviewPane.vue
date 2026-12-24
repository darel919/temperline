<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { computed } from 'vue'
import PreviewCompare from '~/components/preview/PreviewCompare.vue'
import TransportBar from '~/components/preview/TransportBar.vue'
import BrandMark from '~/components/common/BrandMark.vue'
import ProgressLines from '~/components/common/ProgressLines.vue'
import { progressSummary } from '~/clips/clipStatus'
import { percentOf } from '~/components/queue/percent'
import { useWorkspaceContext } from '~/workspace/context'

const workspace = useWorkspaceContext()
const preview = workspace.preview
const clip = computed(() => workspace.queue.selected.value)
const aspect = computed(() => (clip.value?.facts?.shape === '4:3' ? 4 / 3 : 16 / 9))
const active = computed(() => workspace.queue.clips.value.find((item) => item.status === 'converting' || item.status === 'paused' || item.status === 'saving') ?? null)

const emptyText = computed(() => {
  if (!clip.value) return 'Select a clip to see it before and after.'
  if (clip.value.status === 'reading') return 'Reading this clip…'
  if (!clip.value.facts) return "This clip can't be previewed."
  return ''
})

const statusText = computed(() => {
  if (preview.message.value) return preview.message.value
  if (preview.loading.value && !preview.playing.value) return 'Rendering preview…'
  if (preview.preparing.value !== null) return 'Preparing preview…'
  if (preview.reduced.value) return 'Draft preview'
  return ''
})
</script>

<template>
  <section class="stage" aria-labelledby="preview-heading">
    <h2 id="preview-heading" class="sr-only">Preview</h2>
    <div class="stage__picture">
      <div v-if="emptyText" class="stage__empty">
        <BrandMark />
        <p>{{ emptyText }}</p>
      </div>
      <PreviewCompare v-else :before="preview.before.value" :after="preview.after.value" :aspect="aspect" />
      <p class="stage__status" role="status">{{ statusText }}</p>
      <div v-if="active" class="stage__converting">
        <p class="stage__name">{{ active.file.name }}</p>
        <p class="stage__percent">{{ percentOf(active.progress) }}<span>%</span></p>
        <ProgressLines
          class="stage__lines"
          :percent="percentOf(active.progress)"
          :paused="active.status === 'paused'"
          label="Current clip progress"
        />
        <p>{{ active.message ?? (active.progress ? progressSummary(active.progress) : 'Starting…') }}</p>
      </div>
    </div>
    <TransportBar v-if="clip?.facts" />
  </section>
</template>

<style scoped>
.stage {
  background: var(--stage);
  color: var(--stage-text);
}

.stage__picture {
  position: relative;
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: center;
  min-height: 0;
  padding: 0.75rem;
  container-type: size;
}

@media (max-width: 899px) {
  .stage__picture {
    flex: none;
    aspect-ratio: 4 / 3;
    max-height: 56dvh;
    width: 100%;
  }
}

.stage__empty {
  display: grid;
  justify-items: center;
  gap: 0.75rem;
  max-width: 22rem;
  text-align: center;
}

.stage__status {
  position: absolute;
  bottom: 1.25rem;
  left: 50%;
  z-index: 5;
  padding: 0.15rem 0.6rem;
  border-radius: 999px;
  background: rgb(0 0 0 / 0.7);
  color: #fff;
  font-size: 0.75rem;
  white-space: nowrap;
  transform: translateX(-50%);
}

.stage__status:empty {
  display: none;
}

.stage__converting {
  position: absolute;
  inset: 0;
  z-index: 6;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 0.5rem;
  padding: 1.5rem;
  background: rgb(8 9 10 / 0.86);
  color: #eeece8;
  text-align: center;
}

.stage__name {
  font-weight: 650;
  overflow-wrap: anywhere;
}

.stage__percent {
  font-size: clamp(3rem, 12cqh, 5rem);
  font-weight: 800;
  font-variant-numeric: tabular-nums;
  line-height: 1;
}

.stage__percent span {
  font-size: 0.4em;
}

.stage__lines {
  width: min(28rem, 100%);
}
</style>

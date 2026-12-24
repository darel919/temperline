<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { computed, ref, useTemplateRef } from 'vue'
import QueuePanel from '~/components/queue/QueuePanel.vue'
import PreviewPane from '~/components/preview/PreviewPane.vue'
import InspectorPanel from '~/components/inspector/InspectorPanel.vue'
import ConvertBar from '~/components/convert/ConvertBar.vue'
import OutputControls from '~/components/convert/OutputControls.vue'
import EmptyState from '~/components/shell/EmptyState.vue'
import { ACCEPT_ATTRIBUTE } from '~/clips/acceptFile'
import { provideClipIntake } from '~/intake/useClipIntake'
import { tabForKey } from '~/layout/tabKeys'
import { useCompact } from '~/layout/useCompact'
import { provideThumbnails } from '~/thumbnails/useThumbnails'
import { useWorkspaceContext } from '~/workspace/context'

const TABS = [
  { id: 'clips', label: 'Clips' },
  { id: 'adjust', label: 'Adjust' },
  { id: 'output', label: 'Output' },
] as const

type Tab = (typeof TABS)[number]['id']

const workspace = useWorkspaceContext()
const intake = provideClipIntake(workspace.queue)
provideThumbnails({
  clips: workspace.queue.clips,
  output: () => workspace.settings.value.output,
  busy: workspace.conversion.running,
})

const compact = useCompact()
const tab = ref<Tab>('clips')
const tabList = useTemplateRef<HTMLElement>('tabList')
const empty = computed(() => workspace.queue.clips.value.length === 0)
const fileInput = intake.input

function panel(id: Tab) {
  if (!compact.value) return {}
  return { id: `panel-${id}`, role: 'tabpanel', 'aria-labelledby': `tab-${id}`, 'data-hidden': tab.value !== id }
}

function onTabKey(event: KeyboardEvent): void {
  const next = tabForKey(TABS.map((entry) => entry.id), tab.value, event.key)
  if (!next) return
  event.preventDefault()
  tab.value = next
  tabList.value?.querySelector<HTMLElement>(`#tab-${next}`)?.focus()
}

function onChoose(event: Event): void {
  const input = event.target as HTMLInputElement
  void intake.add(input.files).then(() => {
    input.value = ''
  })
}
</script>

<template>
  <div class="page" @dragover="intake.onDragOver" @dragleave="intake.onDragLeave" @drop="intake.onDrop">
    <input
      ref="fileInput"
      class="sr-only"
      type="file"
      multiple
      tabindex="-1"
      aria-hidden="true"
      :accept="ACCEPT_ATTRIBUTE"
      @change="onChoose"
    />
    <main v-if="empty" id="main" class="page">
      <EmptyState />
    </main>
    <template v-else>
      <main id="main" class="workspace">
        <PreviewPane class="workspace__stage" />
        <div v-if="compact" ref="tabList" class="workspace__tabs" role="tablist" aria-label="Workspace" @keydown="onTabKey">
          <button
            v-for="entry in TABS"
            :id="`tab-${entry.id}`"
            :key="entry.id"
            type="button"
            role="tab"
            class="tab"
            :aria-selected="tab === entry.id"
            :aria-controls="`panel-${entry.id}`"
            :tabindex="tab === entry.id ? 0 : -1"
            @click="tab = entry.id"
          >
            {{ entry.label }}
          </button>
        </div>
        <div class="workspace__clips" v-bind="panel('clips')">
          <QueuePanel />
        </div>
        <div class="workspace__adjust" v-bind="panel('adjust')">
          <InspectorPanel />
        </div>
        <div v-if="compact" class="workspace__output" v-bind="panel('output')">
          <OutputControls stacked />
        </div>
      </main>
      <ConvertBar :compact="compact" />
    </template>
    <div v-if="intake.dragging.value" class="drop-veil" aria-hidden="true">Drop to add clips</div>
  </div>
</template>

<style scoped>
.page {
  position: relative;
}

.tab {
  flex: 1;
  min-height: var(--target);
  border: 0;
  border-radius: var(--radius);
  background: none;
  color: var(--text-muted);
  font: inherit;
  font-weight: 650;
  cursor: pointer;
}

.tab[aria-selected='true'] {
  background: var(--surface-pressed);
  color: var(--text);
  box-shadow: 0 1px 3px rgb(0 0 0 / 0.18);
}

.drop-veil {
  position: absolute;
  inset: 0;
  z-index: 40;
  display: grid;
  place-items: center;
  border: 3px dashed var(--fill);
  background: rgb(8 9 10 / 0.82);
  color: #fff;
  font-size: 1.25rem;
  font-weight: 700;
  pointer-events: none;
}
</style>

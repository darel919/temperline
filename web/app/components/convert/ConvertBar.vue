<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { computed, watch } from 'vue'
import AppIcon from '~/components/common/AppIcon.vue'
import OutputControls from '~/components/convert/OutputControls.vue'
import { codecLabel, resolveCodec } from '~/device/codec'
import { notify } from '~/feedback/notices'
import { useWorkspaceContext } from '~/workspace/context'

defineProps<{ compact: boolean }>()

const workspace = useWorkspaceContext()
const output = computed(() => workspace.settings.value.output)
const clips = computed(() => workspace.queue.clips.value)
const running = computed(() => workspace.conversion.running.value)
const readyCount = computed(() => clips.value.filter((clip) => clip.status === 'ready').length)
const doneCount = computed(() => clips.value.filter((clip) => clip.status === 'done').length)
const waiting = computed(() => clips.value.filter((clip) => clip.status === 'waiting').length)

const statusText = computed(() => {
  if (running.value) {
    const state = workspace.conversion.paused.value ? 'Paused' : 'Converting'
    return waiting.value ? `${state}, ${waiting.value} waiting` : state
  }
  if (readyCount.value === 0 && doneCount.value > 0) return `${doneCount.value} of ${clips.value.length} done`
  const report = workspace.device.report.value
  if (!report) return 'Checking this device'
  const codec = resolveCodec(output.value.format, report.encoders)
  return codec ? `Encodes as ${codecLabel(codec)}` : "This browser can't encode video"
})

const convertLabel = computed(() => {
  if (readyCount.value === 0) return 'Convert'
  return `Convert ${readyCount.value} clip${readyCount.value === 1 ? '' : 's'}`
})

watch(
  () => workspace.hot.value,
  (hot) => {
    if (hot) notify('This device is running hot. Conversion may slow down.', 'warning')
  },
)
</script>

<template>
  <footer class="deck">
    <OutputControls v-if="!compact" />
    <div class="deck__go">
      <p class="muted deck__status" role="status">{{ statusText }}</p>
      <div class="deck__buttons">
        <template v-if="running">
          <button type="button" class="btn deck__main" @click="workspace.conversion.togglePause">
            <AppIcon :name="workspace.conversion.paused.value ? 'play' : 'pause'" />
            {{ workspace.conversion.paused.value ? 'Resume' : 'Pause' }}
          </button>
          <button type="button" class="btn deck__main" @click="workspace.conversion.stop"><AppIcon name="stop" /> Stop</button>
        </template>
        <button
          v-else
          type="button"
          class="btn btn--primary deck__main deck__convert"
          :disabled="readyCount === 0 || workspace.benchmark.running.value"
          @click="workspace.conversion.start"
        >
          {{ convertLabel }}
        </button>
      </div>
    </div>
  </footer>
</template>

<style scoped>
.deck {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  justify-content: space-between;
  gap: 0.6rem 1.25rem;
  padding: 0.6rem 1rem calc(0.6rem + env(safe-area-inset-bottom));
  border-top: 1px solid var(--border);
  background: var(--surface);
}

.deck__go {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 1rem;
  margin-left: auto;
}

.deck__status {
  font-size: 0.8125rem;
  text-align: right;
}

.deck__buttons {
  display: flex;
  gap: 0.5rem;
}

.deck__main {
  min-height: 3.25rem;
  padding-inline: 1.5rem;
  font-size: 1rem;
}

.deck__convert {
  min-width: 13rem;
}

@media (max-width: 899px) {
  .deck {
    position: sticky;
    bottom: 0;
    z-index: 20;
  }

  .deck__go {
    flex: 1;
    flex-direction: column;
    align-items: stretch;
    gap: 0.35rem;
  }

  .deck__status {
    text-align: center;
  }

  .deck__main {
    flex: 1;
  }
}
</style>

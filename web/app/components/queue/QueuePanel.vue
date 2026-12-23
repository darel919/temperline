<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { ref } from 'vue'
import type { ClipItem } from '~/clips/clipItem'
import QueueItemRow from '~/components/queue/QueueItemRow.vue'
import UnfinishedJobs from '~/components/queue/UnfinishedJobs.vue'
import { ACCEPT_ATTRIBUTE } from '~/clips/acceptFile'
import { useWorkspaceContext } from '~/workspace/context'
import { messageOf } from '~/feedback/messageOf'
import { notify } from '~/feedback/notices'

const workspace = useWorkspaceContext()
const queue = workspace.queue
const fileInput = ref<HTMLInputElement | null>(null)
const dragging = ref(false)

async function addFiles(files: FileList | File[] | null | undefined): Promise<void> {
  if (!files || files.length === 0) return
  try {
    await queue.addFiles(Array.from(files))
  } catch (error) {
    notify(`The clips couldn't be added. ${messageOf(error)}`, 'error')
  }
}

function onChoose(event: Event): void {
  const input = event.target instanceof HTMLInputElement ? event.target : null
  void addFiles(input?.files)
  if (input) input.value = ''
}

function onDrop(event: DragEvent): void {
  dragging.value = false
  void addFiles(event.dataTransfer?.files)
}

function onDragOver(event: DragEvent): void {
  event.preventDefault()
  dragging.value = true
}

function onDragLeave(event: DragEvent): void {
  const next = event.relatedTarget
  if (next instanceof Node && (event.currentTarget as Node).contains(next)) return
  dragging.value = false
}

async function removeItem(item: ClipItem): Promise<void> {
  try {
    await workspace.conversion.removeClip(item)
  } catch (error) {
    notify(`The clip couldn't be removed. ${messageOf(error)}`, 'error')
  }
}

function openPicker(): void {
  fileInput.value?.click()
}
</script>

<template>
  <section
    class="panel queue"
    :class="{ 'queue--dragging': dragging }"
    aria-labelledby="queue-heading"
    @dragover="onDragOver"
    @dragleave="onDragLeave"
    @drop.prevent="onDrop"
  >
    <header class="panel__header">
      <h2 id="queue-heading">Clips</h2>
      <button type="button" class="btn" @click="openPicker">Add clips</button>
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
    </header>
    <div class="panel__body">
      <UnfinishedJobs />
      <p v-if="queue.clips.value.length === 0" class="empty muted">
        Add .mpg, .mpeg, .vob, .mod or .m2p clips, or drop them here.
      </p>
      <ol v-else class="queue__list">
        <QueueItemRow
          v-for="(item, index) in queue.clips.value"
          :key="item.id"
          :item="item"
          :selected="item.id === queue.selectedId.value"
          :first="index === 0"
          :last="index === queue.clips.value.length - 1"
          @select="queue.selectedId.value = item.id"
          @move="(offset) => queue.move(item.id, offset)"
          @remove="removeItem(item)"
        />
      </ol>
    </div>
  </section>
</template>

<style scoped>
.queue {
  position: relative;
}

.queue--dragging {
  outline: 3px dashed var(--accent);
  outline-offset: -6px;
}

.empty {
  padding: 1rem 0.25rem;
}

.queue__list {
  display: grid;
  gap: 0.6rem;
  margin: 0;
  padding: 0;
  list-style: none;
}
</style>

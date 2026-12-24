<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { nextTick, ref, useTemplateRef } from 'vue'
import type { ClipItem } from '~/clips/clipItem'
import AppIcon from '~/components/common/AppIcon.vue'
import QueueItemRow from '~/components/queue/QueueItemRow.vue'
import UnfinishedJobs from '~/components/queue/UnfinishedJobs.vue'
import { dropIndex } from '~/components/queue/reorder'
import { messageOf } from '~/feedback/messageOf'
import { notify } from '~/feedback/notices'
import { useClipIntake } from '~/intake/useClipIntake'
import { useWorkspaceContext } from '~/workspace/context'

const workspace = useWorkspaceContext()
const queue = workspace.queue
const intake = useClipIntake()
const list = useTemplateRef<HTMLOListElement>('list')
const announcement = ref('')
const drag = ref<{ id: string; pointer: number; target: number } | null>(null)

function rows(): HTMLElement[] {
  return Array.from(list.value?.children ?? []) as HTMLElement[]
}

function indexOf(id: string): number {
  return queue.clips.value.findIndex((clip) => clip.id === id)
}

async function moveTo(id: string, target: number): Promise<void> {
  const item = queue.clips.value[indexOf(id)]
  if (!item) return
  const last = queue.clips.value.length - 1
  const wanted = Math.min(Math.max(target, 0), last)
  if (wanted === indexOf(id)) return
  const focused = document.activeElement
  while (indexOf(id) !== wanted) queue.move(id, indexOf(id) < wanted ? 1 : -1)
  announcement.value = `${item.file.name} moved to position ${wanted + 1} of ${last + 1}.`
  await nextTick()
  if (focused instanceof HTMLElement && focused.isConnected) focused.focus()
}

function startDrag(id: string, event: PointerEvent): void {
  if (event.button !== 0 || drag.value) return
  ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
  drag.value = { id, pointer: event.pointerId, target: indexOf(id) }
}

function moveDrag(event: PointerEvent): void {
  const current = drag.value
  if (!current || current.pointer !== event.pointerId) return
  const midpoints = rows().map((row) => {
    const box = row.getBoundingClientRect()
    return box.top + box.height / 2
  })
  current.target = dropIndex(midpoints, event.clientY, indexOf(current.id))
}

function endDrag(event: PointerEvent): void {
  const current = drag.value
  if (!current || current.pointer !== event.pointerId) return
  drag.value = null
  if (event.type === 'pointerup') void moveTo(current.id, current.target)
}

function dropMarker(index: number): 'before' | 'after' | null {
  const current = drag.value
  if (!current) return null
  const from = indexOf(current.id)
  if (current.target === from) return null
  if (index !== current.target) return null
  return current.target < from ? 'before' : 'after'
}

async function removeItem(item: ClipItem): Promise<void> {
  try {
    await workspace.conversion.removeClip(item)
  } catch (error) {
    notify(`The clip couldn't be removed. ${messageOf(error)}`, 'error')
  }
}
</script>

<template>
  <section class="queue" aria-labelledby="queue-heading">
    <header class="queue__header">
      <h2 id="queue-heading">Clips</h2>
      <button type="button" class="btn" @click="intake.choose"><AppIcon name="plus" /> Add clips</button>
    </header>
    <UnfinishedJobs />
    <ol ref="list" class="queue__list" @pointermove="moveDrag" @pointerup="endDrag" @pointercancel="endDrag">
      <QueueItemRow
        v-for="(item, index) in queue.clips.value"
        :key="item.id"
        :item="item"
        :selected="item.id === queue.selectedId.value"
        :first="index === 0"
        :last="index === queue.clips.value.length - 1"
        :lifted="drag?.id === item.id"
        :marker="dropMarker(index)"
        @select="queue.selectedId.value = item.id"
        @move="(offset) => moveTo(item.id, index + offset)"
        @grab="(event) => startDrag(item.id, event)"
        @retry="queue.retry(item.id)"
        @remove="removeItem(item)"
      />
    </ol>
    <p class="sr-only" role="status">{{ announcement }}</p>
  </section>
</template>

<style scoped>
.queue {
  display: grid;
  gap: 0.75rem;
  align-content: start;
  padding: 0.75rem;
}

.queue__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding-left: 0.25rem;
}

.queue__list {
  display: grid;
  gap: 0.5rem;
  margin: 0;
  padding: 0;
  list-style: none;
}
</style>

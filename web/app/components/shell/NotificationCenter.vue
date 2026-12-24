<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import AppDialog from '~/components/common/AppDialog.vue'
import AppIcon from '~/components/common/AppIcon.vue'
import { clipEntries, headline, type ClipEntry } from '~/feedback/clipEntries'
import { messageOf } from '~/feedback/messageOf'
import { dismissNotice, notify, useNotices } from '~/feedback/notices'
import { useWorkspaceContext } from '~/workspace/context'

const workspace = useWorkspaceContext()
const notices = useNotices()
const open = ref(false)
const seen = ref(new Set<string>())
const entries = computed(() => clipEntries(workspace.queue.clips.value))
const keys = computed(() => [...entries.value.map((entry) => entry.key), ...notices.map((notice) => `notice:${notice.id}`)])
const unseen = computed(() => keys.value.filter((key) => !seen.value.has(key)).length)
const title = computed(() => {
  const fresh = entries.value.filter((entry) => !seen.value.has(entry.key))
  const notice = notices.find((candidate) => !seen.value.has(`notice:${candidate.id}`))
  return headline(fresh, notice?.message ?? null)
})

watch([open, keys], () => {
  if (open.value) seen.value = new Set(keys.value)
})

async function download(entry: ClipEntry): Promise<void> {
  try {
    await workspace.conversion.downloadResult(entry.clip)
  } catch (error) {
    notify(`The file couldn't be downloaded. ${messageOf(error)}`, 'error')
  }
}
</script>

<template>
  <div class="center">
    <button
      type="button"
      class="pill"
      :class="{ 'pill--new': unseen > 0 }"
      aria-haspopup="dialog"
      :aria-label="unseen ? `Notifications, ${unseen} new. ${title}` : 'Notifications'"
      @click="open = true"
    >
      <AppIcon name="bell" />
      <span class="pill__text">{{ title ?? 'Notifications' }}</span>
      <span v-if="unseen" class="pill__count">{{ unseen }}</span>
    </button>
    <p class="sr-only" role="status">{{ title }}</p>
    <AppDialog :open="open" title="Notifications" @close="open = false">
      <p v-if="!keys.length" class="muted">Finished files, warnings and messages appear here.</p>
      <ul v-else class="list">
        <li v-for="entry in entries" :key="entry.clip.id" class="item" :class="{ 'item--ready': entry.ready }">
          <p class="item__title">{{ entry.title }}</p>
          <p v-if="entry.detail" class="muted">{{ entry.detail }}</p>
          <p v-if="entry.ready && workspace.conversion.destination.value === 'folder'" class="muted">Saved in your output folder.</p>
          <div v-if="entry.clip.result" class="item__actions">
            <button
              v-if="entry.clip.result.opfsPath"
              type="button"
              class="btn btn--primary"
              :disabled="workspace.conversion.running.value"
              @click="download(entry)"
            >
              Download
            </button>
            <button type="button" class="btn" @click="workspace.conversion.downloadReport(entry.clip)">Report (JSON)</button>
          </div>
        </li>
        <li v-for="notice in notices" :key="notice.id" class="item item--line" :class="`item--${notice.tone}`">
          <p>{{ notice.message }}</p>
          <button type="button" class="btn btn--quiet btn--icon" aria-label="Dismiss" @click="dismissNotice(notice.id)">
            <AppIcon name="close" />
          </button>
        </li>
      </ul>
      <div class="dialog-actions">
        <button type="button" class="btn" data-autofocus @click="open = false">Close</button>
      </div>
    </AppDialog>
  </div>
</template>

<style scoped>
.center {
  display: flex;
  justify-content: center;
  min-width: 0;
}

.pill {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  max-width: 100%;
  min-width: var(--target);
  min-height: var(--target);
  padding: 0 0.9rem;
  border: 1px solid var(--border);
  border-radius: 999px;
  background: var(--surface);
  color: var(--text-muted);
  font: inherit;
  font-size: 0.85rem;
  font-weight: 600;
  cursor: pointer;
}

.pill--new {
  border-color: var(--fill);
  color: var(--text);
}

.pill__text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.pill__count {
  flex: none;
  min-width: 1.4rem;
  border-radius: 999px;
  background: var(--fill);
  color: var(--fill-text);
  font-size: 0.75rem;
  line-height: 1.4rem;
}

.list {
  display: grid;
  gap: 0.6rem;
  margin: 0;
  padding: 0;
  list-style: none;
}

.item {
  display: grid;
  gap: 0.4rem;
  padding: 0.8rem;
  border: 1px solid var(--border);
  border-radius: var(--radius-large);
  overflow-wrap: anywhere;
}

.item--line {
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: center;
}

.item--ready {
  border-color: var(--ok);
}

.item--warning {
  border-color: var(--accent);
}

.item--error {
  border-color: var(--danger);
}

.item__title {
  font-weight: 650;
}

.item__actions {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem;
}
</style>

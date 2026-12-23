// SPDX-License-Identifier: AGPL-3.0-only

import { computed, ref } from 'vue'
import { notify } from '~/feedback/notices'
import { probeClip } from '~/clips/probeClip'
import { createClipItem, DEFAULT_CLIP_SETTINGS, type ClipItem } from '~/clips/clipItem'
import { isAcceptedClip, refusedMessage } from '~/clips/acceptFile'
import type { ClipSettings } from '~/engine/contract'

export type ClipQueue = ReturnType<typeof useClipQueue>

export function useClipQueue(claim: (item: ClipItem) => void) {
  const clips = ref<ClipItem[]>([])
  const selectedId = ref<string | null>(null)
  const selected = computed(() => clips.value.find((clip) => clip.id === selectedId.value) ?? null)

  async function addFiles(files: File[]): Promise<void> {
    const accepted = files.filter(isAcceptedClip)
    const refused = files.filter((file) => !isAcceptedClip(file)).map((file) => file.name)
    if (refused.length > 0) notify(refusedMessage(refused), 'warning')
    if (accepted.length === 0) return
    const firstNew = clips.value.length
    clips.value.push(...accepted.map(createClipItem))
    clips.value.slice(firstNew).forEach(claim)
    if (selectedId.value === null) selectedId.value = clips.value[firstNew]?.id ?? null
    for (const item of clips.value.slice(firstNew)) {
      await probeClip(item)
      if (item.status === 'unreadable') notify(`${item.file.name} couldn't be read. ${item.message ?? ''}`.trim(), 'error')
    }
  }

  function remove(id: string): void {
    const index = clips.value.findIndex((clip) => clip.id === id)
    if (index < 0) return
    clips.value.splice(index, 1)
    if (selectedId.value === id) selectedId.value = clips.value[index]?.id ?? clips.value[index - 1]?.id ?? null
  }

  function move(id: string, offset: -1 | 1): void {
    const index = clips.value.findIndex((clip) => clip.id === id)
    const target = index + offset
    if (index < 0 || target < 0 || target >= clips.value.length) return
    const [moved] = clips.value.splice(index, 1)
    if (moved) clips.value.splice(target, 0, moved)
  }

  function patchSettings(id: string, patch: Partial<ClipSettings>): void {
    const clip = clips.value.find((item) => item.id === id)
    if (clip) clip.settings = { ...clip.settings, ...patch }
  }

  function resetSettings(id: string): void {
    patchSettings(id, { ...DEFAULT_CLIP_SETTINGS, trim: null })
  }

  function retry(id: string): void {
    const clip = clips.value.find((item) => item.id === id)
    if (!clip || (clip.status !== 'failed' && clip.status !== 'cancelled')) return
    clip.status = 'ready'
    clip.message = null
  }

  return { clips, selectedId, selected, addFiles, remove, move, patchSettings, resetSettings, retry }
}

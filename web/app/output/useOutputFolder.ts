// SPDX-License-Identifier: AGPL-3.0-only

import { computed, shallowRef } from 'vue'
import { deleteFolderHandle, loadFolderHandle, saveFolderHandle } from '~/storage/handleStore'
import { isDomError } from '~/storage/domErrors'
import { notify } from '~/feedback/notices'

const PERMISSION = { mode: 'readwrite' } as const

export function useOutputFolder() {
  const supported = 'showDirectoryPicker' in window
  const handle = shallowRef<FileSystemDirectoryHandle | null>(null)
  const name = computed(() => handle.value?.name ?? null)

  async function restore(): Promise<void> {
    if (!supported) return
    try {
      handle.value = await loadFolderHandle()
    } catch {
      notify("The saved output folder couldn't be read. Choose it again.", 'warning')
    }
  }

  async function choose(): Promise<void> {
    if (!supported) return
    try {
      const picked = await window.showDirectoryPicker({ mode: 'readwrite' })
      await saveFolderHandle(picked)
      handle.value = picked
    } catch (error) {
      if (isDomError(error, 'AbortError')) return
      throw error
    }
  }

  async function forget(): Promise<void> {
    await deleteFolderHandle()
    handle.value = null
  }

  async function ensureWritable(): Promise<boolean> {
    const current = handle.value
    if (!current) return false
    if ((await current.queryPermission(PERMISSION)) === 'granted') return true
    return (await current.requestPermission(PERMISSION)) === 'granted'
  }

  return { supported, handle, name, restore, choose, forget, ensureWritable }
}

export type OutputFolder = ReturnType<typeof useOutputFolder>

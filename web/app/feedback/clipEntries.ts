// SPDX-License-Identifier: AGPL-3.0-only

import type { ClipItem } from '~/clips/clipItem'

export interface ClipEntry {
  key: string
  clip: ClipItem
  title: string
  detail: string | null
  ready: boolean
}

function titleOf(clip: ClipItem): string {
  if (clip.status === 'failed') return `${clip.file.name} didn't convert`
  if (clip.status === 'unreadable') return `${clip.file.name} couldn't be read`
  if (clip.status === 'cancelled') return `${clip.file.name} was stopped`
  if (clip.result) return `${clip.result.savedName} is ready`
  if (clip.status === 'paused') return `${clip.file.name} is paused`
  if (clip.job) return `${clip.file.name} can be resumed`
  return clip.file.name
}

export function clipEntries(clips: readonly ClipItem[]): ClipEntry[] {
  return clips
    .filter((clip) => clip.result || clip.message || clip.status === 'failed' || clip.status === 'cancelled')
    .map((clip) => ({
      key: `${clip.id}:${clip.status}:${clip.result?.savedName ?? ''}:${clip.message ?? ''}`,
      clip,
      title: titleOf(clip),
      detail: clip.message,
      ready: clip.result !== null && clip.status !== 'failed',
    }))
}

export function headline(unseen: readonly ClipEntry[], latestNotice: string | null): string | null {
  const ready = unseen.filter((entry) => entry.ready)
  if (ready.length > 1) return `${ready.length} files are ready`
  return ready[0]?.title ?? latestNotice ?? unseen[0]?.title ?? null
}

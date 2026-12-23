// SPDX-License-Identifier: AGPL-3.0-only

import type { Progress } from '~/engine/contract'
import type { ClipStatus } from '~/clips/clipItem'

const STATUS_LABELS: Record<ClipStatus, string> = {
  reading: 'Reading',
  ready: 'Ready',
  waiting: 'Waiting',
  converting: 'Converting',
  paused: 'Paused',
  saving: 'Saving',
  done: 'Done',
  failed: 'Failed',
  cancelled: 'Stopped',
  unreadable: "Can't read this file",
}

export function statusLabel(status: ClipStatus): string {
  return STATUS_LABELS[status]
}

export function progressSummary(progress: Progress): string {
  const frames = `${progress.framesDone.toLocaleString()} of ${progress.framesTotal.toLocaleString()} frames`
  if (progress.secondsRemaining === null) return frames
  return `${frames} · about ${formatDuration(progress.secondsRemaining)} left`
}

export function formatDuration(totalSeconds: number): string {
  const seconds = Math.max(0, Math.round(totalSeconds))
  const minutes = Math.floor(seconds / 60)
  const rest = seconds % 60
  if (minutes === 0) return `${rest} s`
  return `${minutes} min ${rest} s`
}

export function formatClock(totalSeconds: number): string {
  const seconds = Math.max(0, Math.floor(totalSeconds))
  const minutes = Math.floor(seconds / 60)
  const rest = String(seconds % 60).padStart(2, '0')
  return `${minutes}:${rest}`
}

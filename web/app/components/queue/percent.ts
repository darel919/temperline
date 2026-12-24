// SPDX-License-Identifier: AGPL-3.0-only

import type { Progress } from '~/engine/contract'

export function percentOf(progress: Progress | null): number {
  if (!progress || progress.framesTotal === 0) return 0
  return Math.min(100, Math.round((progress.framesDone / progress.framesTotal) * 100))
}

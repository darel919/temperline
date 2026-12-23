// SPDX-License-Identifier: AGPL-3.0-only

import type { Progress } from '../contract'

const REPORT_INTERVAL_MS = 100

export function progressReporter(onProgress: (progress: Progress) => void): (done: number, total: number) => void {
  const started = performance.now()
  let reported = 0
  return (framesDone, framesTotal) => {
    const now = performance.now()
    if (framesDone < framesTotal && now - reported < REPORT_INTERVAL_MS) return
    reported = now
    const perFrame = (now - started) / framesDone / 1000
    const secondsRemaining = framesDone > 0 ? Math.max(0, framesTotal - framesDone) * perFrame : null
    onProgress({ framesDone, framesTotal, secondsRemaining })
  }
}

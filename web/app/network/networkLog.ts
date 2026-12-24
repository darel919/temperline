// SPDX-License-Identifier: AGPL-3.0-only

import { reactive } from 'vue'

export interface NetworkEntry {
  id: number
  url: string
  initiator: string
  bytes: number
  durationMs: number
}

const MAX_ENTRIES = 500

const entries = reactive<NetworkEntry[]>([])
let nextId = 1
let started = false

function record(timing: PerformanceResourceTiming): void {
  entries.push({
    id: nextId,
    url: timing.name,
    initiator: timing.initiatorType,
    bytes: timing.transferSize,
    durationMs: Math.round(timing.duration),
  })
  nextId += 1
  if (entries.length > MAX_ENTRIES) entries.splice(0, entries.length - MAX_ENTRIES)
}

export function startNetworkLog(): void {
  if (started || !PerformanceObserver.supportedEntryTypes.includes('resource')) return
  started = true
  const observer = new PerformanceObserver((list) => {
    for (const entry of list.getEntries()) {
      if (entry instanceof PerformanceResourceTiming) record(entry)
    }
  })
  observer.observe({ type: 'resource', buffered: true })
}

export function useNetworkEntries(): NetworkEntry[] {
  return entries
}

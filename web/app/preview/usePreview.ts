// SPDX-License-Identifier: AGPL-3.0-only

import { computed, onUnmounted, ref, shallowRef, watch, type ComputedRef, type Ref } from 'vue'
import type { ClipItem } from '~/clips/clipItem'
import type { OutputSettings } from '~/engine/contract'
import { requestPreviewFrame } from '~/preview/previewRequest'
import type { JobOutcome } from '~/conversion/engineJob'

export interface PreviewSource {
  clip: ComputedRef<ClipItem | null>
  output: ComputedRef<OutputSettings>
  fullQuality: ComputedRef<boolean>
  busy: Ref<boolean>
}

export interface PreviewRange {
  start: number
  end: number
}

const SETTLE_MS = 250

function closeBitmaps(...bitmaps: (ImageBitmap | null | undefined)[]): void {
  for (const bitmap of bitmaps) bitmap?.close()
}

export function usePreview(source: PreviewSource) {
  const position = ref(0)
  const before = shallowRef<ImageBitmap | null>(null)
  const after = shallowRef<ImageBitmap | null>(null)
  const reduced = ref(false)
  const loading = ref(false)
  const playing = ref(false)
  const message = ref<string | null>(null)
  let latestId = ''
  let clockOrigin = 0
  let clockStart = 0
  let settleTimer: ReturnType<typeof setTimeout> | null = null

  const range = computed<PreviewRange>(() => {
    const clip = source.clip.value
    const trim = clip?.settings.trim
    if (trim) return { start: trim.start, end: trim.end }
    return { start: 0, end: clip?.facts?.durationSeconds ?? 0 }
  })

  const frameSeconds = computed(() => {
    const frameRate = source.clip.value?.facts?.frameRate
    return frameRate ? frameRate[1] / frameRate[0] : 0.02
  })

  function clamp(seconds: number): number {
    return Math.min(Math.max(seconds, range.value.start), range.value.end)
  }

  function showFrame(outcome: Extract<JobOutcome, { type: 'previewed' }>): void {
    closeBitmaps(before.value, after.value)
    before.value = outcome.before
    after.value = outcome.after
    reduced.value = outcome.reduced
  }

  function requestAt(seconds: number): void {
    const clip = source.clip.value
    if (!clip?.facts || source.busy.value) return
    const id = crypto.randomUUID()
    latestId = id
    loading.value = true
    message.value = null
    void requestPreviewFrame({
      clip,
      output: source.output.value,
      atSeconds: seconds,
      fullQuality: source.fullQuality.value,
      id,
    }).then((outcome) => settle(id, outcome))
  }

  function advancePlayback(): void {
    const next = clockOrigin + (performance.now() - clockStart) / 1000
    if (next >= range.value.end) {
      playing.value = false
      position.value = range.value.end
      return
    }
    position.value = next
    requestAt(next)
  }

  function settle(id: string, outcome: JobOutcome): void {
    if (outcome.type === 'previewed') {
      if (id !== latestId) {
        closeBitmaps(outcome.before, outcome.after)
        return
      }
      loading.value = false
      showFrame(outcome)
      if (playing.value) advancePlayback()
      return
    }
    if (id !== latestId) return
    loading.value = false
    if (outcome.type === 'failed') {
      playing.value = false
      message.value = outcome.message
    }
  }

  function scheduleSettle(): void {
    if (settleTimer !== null) clearTimeout(settleTimer)
    settleTimer = setTimeout(() => {
      settleTimer = null
      position.value = clamp(position.value)
      requestAt(position.value)
    }, SETTLE_MS)
  }

  function play(): void {
    if (!source.clip.value?.facts) return
    if (position.value >= range.value.end) position.value = range.value.start
    clockOrigin = position.value
    clockStart = performance.now()
    playing.value = true
    requestAt(position.value)
  }

  function pause(): void {
    playing.value = false
  }

  function seek(seconds: number): void {
    playing.value = false
    position.value = clamp(seconds)
    requestAt(position.value)
  }

  watch(
    () => source.clip.value?.id,
    () => {
      playing.value = false
      position.value = range.value.start
      scheduleSettle()
    },
  )

  watch(
    () =>
      JSON.stringify([
        Boolean(source.clip.value?.facts),
        source.clip.value?.settings ?? null,
        source.output.value,
        source.fullQuality.value,
      ]),
    () => {
      playing.value = false
      scheduleSettle()
    },
  )

  watch(source.busy, (busy) => {
    if (busy) playing.value = false
    else scheduleSettle()
  })

  onUnmounted(() => {
    if (settleTimer !== null) clearTimeout(settleTimer)
    closeBitmaps(before.value, after.value)
  })

  return { position, before, after, reduced, loading, playing, message, range, frameSeconds, play, pause, seek }
}

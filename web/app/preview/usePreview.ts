// SPDX-License-Identifier: AGPL-3.0-only

import { computed, onUnmounted, ref, shallowRef, watch, type ComputedRef, type Ref } from 'vue'
import type { ClipItem } from '~/clips/clipItem'
import type { OutputSettings } from '~/engine/contract'
import { requestPreviewFrame } from '~/preview/previewRequest'
import type { JobOutcome } from '~/conversion/engineJob'
import { useProxy } from '~/preview/useProxy'
import type { PicturePair } from '~/preview/proxyDecoder'
import { closeStills, wholeStill, type Still } from '~/preview/still'

export interface PreviewSource {
  clip: ComputedRef<ClipItem | null>
  output: ComputedRef<OutputSettings>
  fullQuality: ComputedRef<boolean>
  busy: Ref<boolean>
  yielding: ComputedRef<boolean>
  proxyEligible: ComputedRef<boolean>
}

export interface PreviewRange {
  start: number
  end: number
}

const SETTLE_MS = 250

export function usePreview(source: PreviewSource) {
  const position = ref(0)
  const before = shallowRef<Still | null>(null)
  const after = shallowRef<Still | null>(null)
  const reduced = ref(false)
  const loading = ref(false)
  const playing = ref(false)
  const message = ref<string | null>(null)
  let latestId = ''
  let clockOrigin = 0
  let clockStart = 0
  let settleTimer: ReturnType<typeof setTimeout> | null = null
  let tickHandle = 0
  let peekedAt = 0
  const proxy = useProxy({
    clip: source.clip,
    output: source.output,
    eligible: source.proxyEligible,
    yielding: source.yielding,
  })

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

  function showPictures(pictures: PicturePair, draft: boolean): void {
    closeStills(before.value, after.value)
    before.value = pictures.before
    after.value = pictures.after
    reduced.value = draft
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

  function settle(id: string, outcome: JobOutcome): void {
    if (outcome.type === 'previewed') {
      const pictures = { before: wholeStill(outcome.before), after: wholeStill(outcome.after) }
      if (id !== latestId) {
        closeStills(pictures.before, pictures.after)
        return
      }
      loading.value = false
      showPictures(pictures, outcome.reduced)
      return
    }
    if (id !== latestId) return
    loading.value = false
    if (outcome.type === 'failed') {
      playing.value = false
      message.value = outcome.message
    }
  }

  async function showProxy(seconds: number, current: () => boolean): Promise<void> {
    const pictures = await proxy.picturesAt(seconds)
    if (!pictures) return
    if (!current()) {
      closeStills(pictures.before, pictures.after)
      return
    }
    latestId = ''
    loading.value = false
    showPictures(pictures, true)
  }

  async function tick(): Promise<void> {
    if (!playing.value) return
    const next = clockOrigin + (performance.now() - clockStart) / 1000
    if (next >= range.value.end) {
      halt()
      position.value = range.value.end
      requestAt(position.value)
      return
    }
    if (proxy.covers(next)) {
      position.value = next
      await showProxy(next, () => playing.value)
    } else if (proxy.arriving(next)) {
      holdClock()
    } else if (!loading.value) {
      position.value = next
      requestAt(next)
    }
    if (playing.value) schedule()
  }

  function holdClock(): void {
    clockOrigin = position.value
    clockStart = performance.now()
  }

  function schedule(): void {
    cancelAnimationFrame(tickHandle)
    tickHandle = requestAnimationFrame(() => void tick())
  }

  function halt(): void {
    playing.value = false
    cancelAnimationFrame(tickHandle)
  }

  function peek(seconds: number): void {
    halt()
    peekedAt = clamp(seconds)
    const wanted = peekedAt
    void showProxy(wanted, () => peekedAt === wanted)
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
    holdClock()
    playing.value = true
    schedule()
  }

  function pause(): void {
    if (!playing.value) return
    halt()
    requestAt(position.value)
  }

  function seek(seconds: number): void {
    halt()
    peekedAt = Number.NaN
    position.value = clamp(seconds)
    requestAt(position.value)
  }

  watch(
    () => source.clip.value?.id,
    () => {
      halt()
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
      halt()
      scheduleSettle()
    },
  )

  watch(source.busy, (busy) => {
    if (busy) halt()
    else scheduleSettle()
  })

  onUnmounted(() => {
    if (settleTimer !== null) clearTimeout(settleTimer)
    halt()
    closeStills(before.value, after.value)
  })

  const preparing = computed(() => {
    const duration = source.clip.value?.facts?.durationSeconds
    if (!proxy.generating.value || !duration) return null
    return Math.min(1, proxy.readySeconds.value / duration)
  })

  return { position, before, after, reduced, loading, playing, message, range, frameSeconds, preparing, play, pause, seek, peek }
}

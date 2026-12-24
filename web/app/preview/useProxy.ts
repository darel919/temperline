// SPDX-License-Identifier: AGPL-3.0-only

import { onUnmounted, ref, shallowRef, toRaw, watch, type ComputedRef } from 'vue'
import { plainCopy, type ClipItem } from '~/clips/clipItem'
import { postToEngine, onEngineEvent } from '~/conversion/engineClient'
import type { OutputSettings, WorkerEvent } from '~/engine/contract'
import { PROXY_BYTE_BUDGET } from '~/engine/encoder/proxyCodec'
import { messageOf } from '~/feedback/messageOf'
import { notify } from '~/feedback/notices'
import { ProxyDecoder, type PicturePair } from '~/preview/proxyDecoder'
import { ProxyTrack } from '~/preview/proxyTrack'
import { ProxyShelf } from '~/preview/proxyShelf'

export interface ProxySource {
  clip: ComputedRef<ClipItem | null>
  output: ComputedRef<OutputSettings>
  eligible: ComputedRef<boolean>
  yielding: ComputedRef<boolean>
}

const DEBOUNCE_MS = 800
const BYTE_LIMIT = PROXY_BYTE_BUDGET * 1.5
const ARRIVING_SECONDS = 3

export function useProxy(source: ProxySource) {
  const readySeconds = ref(0)
  const generating = ref(false)
  const decoder = shallowRef<ProxyDecoder | null>(null)
  let jobId: string | null = null
  let jobName = ''
  let jobClip = ''
  let jobKey = ''
  const shelf = new ProxyShelf(PROXY_BYTE_BUDGET)
  let timer: ReturnType<typeof setTimeout> | null = null
  const unavailable = new Set<string>()

  function halt(): void {
    if (timer !== null) clearTimeout(timer)
    timer = null
    if (jobId !== null) postToEngine({ type: 'stopProxy', id: jobId })
    jobId = null
    generating.value = false
  }

  function discard(): void {
    halt()
    decoder.value?.close()
    decoder.value = null
    readySeconds.value = 0
  }

  function start(): void {
    const clip = source.clip.value
    if (!clip?.facts || !source.eligible.value || source.yielding.value || unavailable.has(clip.id)) return
    jobId = crypto.randomUUID()
    jobName = clip.file.name
    jobClip = clip.id
    jobKey = selection()
    generating.value = true
    postToEngine({
      type: 'proxy',
      id: jobId,
      file: toRaw(clip.file),
      clip: { ...plainCopy(clip.settings), trim: null },
      output: plainCopy(source.output.value),
    })
  }

  function restart(): void {
    discard()
    const held = source.eligible.value ? shelf.take(selection()) : null
    if (held) {
      decoder.value = new ProxyDecoder(held)
      readySeconds.value = held.readySeconds
    } else timer = setTimeout(start, DEBOUNCE_MS)
  }

  function selection(): string {
    const clip = source.clip.value
    return JSON.stringify([
      clip?.id,
      Boolean(clip?.facts),
      clip ? { ...clip.settings, trim: null } : null,
      source.output.value.detail,
      source.eligible.value,
    ])
  }

  function receive(event: WorkerEvent): void {
    if (event.id !== jobId) return
    if (event.type === 'proxyChunks') {
      decoder.value ??= new ProxyDecoder(new ProxyTrack(event.width, event.height))
      const track = decoder.value.track
      track.add(event.chunks)
      readySeconds.value = track.readySeconds
      if (track.bytes > BYTE_LIMIT) halt()
    } else if (event.type === 'proxyEnded') {
      jobId = null
      generating.value = false
      if (event.complete && decoder.value) {
        decoder.value.track.complete = true
        shelf.put(jobKey, decoder.value.track)
      } else {
        unavailable.add(jobClip)
        discard()
      }
    } else if (event.type === 'failed') {
      jobId = null
      discard()
      notify(`The preview of ${jobName} couldn't be prepared. ${event.message}`, 'warning')
    }
  }

  async function picturesAt(seconds: number): Promise<PicturePair | null> {
    const active = decoder.value
    if (!active?.track.covers(seconds)) return null
    try {
      return await active.picturesAt(seconds)
    } catch (error) {
      if (decoder.value === active) {
        discard()
        unavailable.add(jobClip)
        notify(`The preview of ${jobName} couldn't be played. ${messageOf(error)}`, 'warning')
      }
      return null
    }
  }

  function covers(seconds: number): boolean {
    return decoder.value?.track.covers(seconds) ?? false
  }

  function arriving(seconds: number): boolean {
    return generating.value && !covers(seconds) && seconds - readySeconds.value <= ARRIVING_SECONDS
  }

  const stopListening = onEngineEvent(receive)

  watch(selection, restart, { immediate: true })

  watch(source.yielding, (yielding) => {
    if (!yielding) {
      if (!decoder.value?.track.complete) restart()
    } else if (!decoder.value?.track.complete) discard()
  })

  onUnmounted(() => {
    stopListening()
    discard()
  })

  return { readySeconds, generating, covers, arriving, picturesAt }
}

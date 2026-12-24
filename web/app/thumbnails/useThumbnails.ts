// SPDX-License-Identifier: AGPL-3.0-only

import { inject, onUnmounted, provide, shallowReactive, watch, type InjectionKey, type Ref } from 'vue'
import { plainCopy, type ClipItem } from '~/clips/clipItem'
import type { OutputSettings } from '~/engine/contract'
import { runEngineJob } from '~/conversion/engineJob'

export type Thumbnails = ReadonlyMap<string, ImageBitmap | null>

export interface ThumbnailSource {
  clips: Ref<ClipItem[]>
  output: () => OutputSettings
  busy: Ref<boolean>
}

const THUMBNAIL_WIDTH = 240
const SAMPLE_AT_SECONDS = 2
const THUMBNAILS_KEY: InjectionKey<Thumbnails> = Symbol('thumbnails')

async function render(clip: ClipItem, output: OutputSettings): Promise<ImageBitmap | null> {
  const outcome = await runEngineJob({
    type: 'preview',
    id: crypto.randomUUID(),
    file: clip.file,
    clip: { ...plainCopy(clip.settings), remaster: false, stabilise: false },
    output,
    atSeconds: Math.min(SAMPLE_AT_SECONDS, (clip.facts?.durationSeconds ?? 0) / 2),
    fullQuality: false,
  })
  if (outcome.type !== 'previewed') return null
  try {
    return await createImageBitmap(outcome.after, { resizeWidth: THUMBNAIL_WIDTH, resizeQuality: 'medium' })
  } finally {
    outcome.before.close()
    outcome.after.close()
  }
}

export function provideThumbnails(source: ThumbnailSource): Thumbnails {
  const thumbnails = shallowReactive(new Map<string, ImageBitmap | null>())
  let working = false

  function discardRemoved(): void {
    const ids = new Set(source.clips.value.map((clip) => clip.id))
    for (const [id, bitmap] of thumbnails) {
      if (ids.has(id)) continue
      bitmap?.close()
      thumbnails.delete(id)
    }
  }

  function nextClip(): ClipItem | undefined {
    if (source.busy.value) return undefined
    return source.clips.value.find((clip) => clip.facts && !thumbnails.has(clip.id))
  }

  async function fill(): Promise<void> {
    if (working) return
    working = true
    try {
      for (let clip = nextClip(); clip; clip = nextClip()) {
        thumbnails.set(clip.id, await render(clip, plainCopy(source.output())).catch(() => null))
        discardRemoved()
      }
    } finally {
      working = false
    }
  }

  watch(
    () => [source.busy.value, source.clips.value.map((clip) => `${clip.id}:${Boolean(clip.facts)}`).join()],
    () => {
      discardRemoved()
      void fill()
    },
    { immediate: true },
  )
  onUnmounted(() => {
    for (const bitmap of thumbnails.values()) bitmap?.close()
    thumbnails.clear()
  })
  provide(THUMBNAILS_KEY, thumbnails)
  return thumbnails
}

export function useThumbnails(): Thumbnails {
  const thumbnails = inject(THUMBNAILS_KEY)
  if (!thumbnails) throw new Error('Thumbnails are not provided.')
  return thumbnails
}

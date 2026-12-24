// SPDX-License-Identifier: AGPL-3.0-only

import { expect, mock, test } from 'bun:test'
import { computed, effectScope, nextTick, ref } from 'vue'

const posted: { type: string; id: string; file?: File }[] = []
let deliver: (event: unknown) => void = () => {}

mock.module('~/conversion/engineClient', () => ({
  postToEngine: (request: (typeof posted)[number]) => posted.push(request),
  onEngineEvent: (listener: typeof deliver) => {
    deliver = listener
    return () => {}
  },
}))
mock.module('~/clips/clipItem', () => ({ plainCopy: <T>(value: T) => JSON.parse(JSON.stringify(value)) as T }))
mock.module('~/feedback/messageOf', () => ({ messageOf: String }))
mock.module('~/feedback/notices', () => ({ notify: () => {} }))
const proxyTrack = await import('../app/preview/proxyTrack')
mock.module('~/preview/proxyTrack', () => proxyTrack)

const { useProxy } = await import('../app/preview/useProxy')

const clipNamed = (id: string) => ({ id, facts: {}, settings: {}, file: new File(['a'], `${id}.mpg`) })

test('a clip too slow to preview does not turn previews off for other clips', async () => {
  const clip = ref(clipNamed('slow'))
  const delay = () => new Promise((resolve) => setTimeout(resolve, 850))
  const requests = () => posted.filter((request) => request.type === 'proxy')
  const scope = effectScope()
  scope.run(() =>
    useProxy({
      clip: computed(() => clip.value) as never,
      output: computed(() => ({ detail: 'natural' })) as never,
      eligible: computed(() => true),
      yielding: computed(() => false),
    }),
  )
  await delay()
  deliver({ type: 'proxyEnded', id: requests()[0].id, complete: false })

  clip.value = clipNamed('fast')
  await nextTick()
  await delay()
  expect(requests()).toHaveLength(2)

  clip.value = clipNamed('slow')
  await nextTick()
  await delay()
  expect(requests()).toHaveLength(2)
  scope.stop()
})

test('playback waits for a preview that is about to reach the playhead', async () => {
  const scope = effectScope()
  const proxy = scope.run(() =>
    useProxy({
      clip: computed(() => clipNamed('arriving')) as never,
      output: computed(() => ({ detail: 'natural' })) as never,
      eligible: computed(() => true),
      yielding: computed(() => false),
    }),
  )!
  expect(proxy.arriving(1)).toBe(false)
  await new Promise((resolve) => setTimeout(resolve, 850))

  expect(proxy.arriving(1)).toBe(true)
  expect(proxy.arriving(60)).toBe(false)
  scope.stop()
})

test('a prepared preview is reused when its clip is selected again', async () => {
  const delay = () => new Promise((resolve) => setTimeout(resolve, 850))
  const requests = () => posted.filter((request) => request.type === 'proxy')
  const first = { ...clipNamed('first'), settings: { remaster: true } }
  const clip = ref(first)
  const scope = effectScope()
  const proxy = scope.run(() =>
    useProxy({
      clip: computed(() => clip.value) as never,
      output: computed(() => ({ detail: 'natural' })) as never,
      eligible: computed(() => true),
      yielding: computed(() => false),
    }),
  )!
  await delay()
  const id = requests().at(-1)!.id
  const chunk = { seconds: 2, keyframe: true, data: new Uint8Array(8) }
  deliver({ type: 'proxyChunks', id, width: 2, height: 2, chunks: [chunk] })
  deliver({ type: 'proxyEnded', id, complete: true })
  const made = requests().length

  clip.value = { ...clipNamed('second'), settings: { remaster: true } }
  await nextTick()
  clip.value = first
  await nextTick()
  await delay()
  expect(proxy.covers(2)).toBe(true)
  expect(requests()).toHaveLength(made)

  clip.value = { ...first, settings: { remaster: false } }
  await nextTick()
  expect(proxy.covers(2)).toBe(false)
  await delay()
  expect(requests()).toHaveLength(made + 1)
  scope.stop()
})

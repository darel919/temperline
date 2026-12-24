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
mock.module('~/engine/encoder/proxyCodec', () => ({ PROXY_BYTE_BUDGET: 1 }))
mock.module('~/feedback/messageOf', () => ({ messageOf: String }))
mock.module('~/feedback/notices', () => ({ notify: () => {} }))
mock.module('~/preview/proxyDecoder', () => ({ ProxyDecoder: class {} }))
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

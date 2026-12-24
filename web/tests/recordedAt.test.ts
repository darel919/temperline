// SPDX-License-Identifier: AGPL-3.0-only

import { expect, test } from 'bun:test'
import { recordedAtOf } from '../app/clips/recordedAt'
import { takeSharedFiles } from '../app/share/shareInbox'

test('a shared file has no recording date, a picked file keeps its own', async () => {
  const request = new Request('http://localhost/share-inbox/1/00000.MPG')
  const stored = new Map([[request.url, new Response('clip')]])
  Object.assign(globalThis, {
    window: { caches: true },
    caches: {
      open: async () => ({
        keys: async () => [request],
        match: async () => stored.get(request.url),
        delete: async () => stored.delete(request.url),
      }),
    },
  })
  const [shared] = await takeSharedFiles()
  expect(recordedAtOf(shared!)).toBeNull()
  expect(recordedAtOf(new File(['x'], 'a.mpg', { lastModified: 1_344_000_000_000 }))).toBe(1_344_000_000)
})

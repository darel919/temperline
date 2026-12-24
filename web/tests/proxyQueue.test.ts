// SPDX-License-Identifier: AGPL-3.0-only

import { expect, mock, test } from 'bun:test'

let finishPreview = () => {}

mock.module('../app/engine/loadEngine', () => ({ loadEngine: async () => {} }))
mock.module('../app/engine/jobs/proxy', () => ({
  streamProxy: () =>
    new Promise<boolean>((resolve) => {
      finishPreview = () => resolve(true)
    }),
}))

const { ProxyQueue } = await import('../app/engine/jobs/proxyQueue')

const settle = () => new Promise((resolve) => setTimeout(resolve, 0))

test("releasing one clip does not wait for another clip's preview", async () => {
  const queue = new ProxyQueue(() => {}, () => {})
  const shown = new File(['a'], 'a.mpg')
  queue.start({ type: 'proxy', id: '1', file: shown } as Parameters<typeof queue.start>[0])
  await settle()

  let released = false
  void queue.drained(new File(['bb'], 'b.mpg')).then(() => (released = true))
  await settle()
  expect(released).toBe(true)

  let ownReleased = false
  void queue.drained(shown).then(() => (ownReleased = true))
  await settle()
  expect(ownReleased).toBe(false)
  finishPreview()
  await settle()
  expect(ownReleased).toBe(true)
})

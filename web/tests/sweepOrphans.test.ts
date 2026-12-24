// SPDX-License-Identifier: AGPL-3.0-only

import { expect, test } from 'bun:test'
import { sweepOrphans } from '../app/output/sweepOrphans'

test('only unheld leftover outputs are removed, and saved jobs stay', async () => {
  const entries = new Map([
    ['old.mp4', 'file'],
    ['old 2.mp4.partial', 'file'],
    ['busy.mp4.partial', 'file'],
    ['jobs', 'directory'],
  ])
  const root = {
    async *entries() {
      for (const [name, kind] of entries) yield [name, { kind }]
    },
    removeEntry: async (name: string) => {
      entries.delete(name)
    },
  } as unknown as FileSystemDirectoryHandle
  await sweepOrphans(root, async (lock) => (lock.endsWith('.busy.mp4') ? null : () => undefined))
  expect([...entries.keys()]).toEqual(['busy.mp4.partial', 'jobs'])
})

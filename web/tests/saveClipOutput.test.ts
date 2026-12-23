// SPDX-License-Identifier: AGPL-3.0-only

import { expect, test } from 'bun:test'
import { saveClipOutput } from '../app/output/saveClipOutput'
import { saveToFolder } from '../app/output/saveToFolder'

test('a download carries the reserved output name', async () => {
  const link = { href: '', download: '', click: () => undefined, remove: () => undefined }
  Object.assign(globalThis, { document: { createElement: () => link, body: { append: () => undefined } } })
  Object.defineProperty(navigator, 'storage', {
    configurable: true,
    value: {
      getDirectory: async () => ({
        getFileHandle: async (name: string) => ({ getFile: async () => new File(['movie'], name) }),
      }),
    },
  })
  const saved = await saveClipOutput('00000 2.mp4', '00000', { destination: 'download', directory: null })
  expect(saved).toBe('00000 2.mp4')
  expect(link.download).toBe('00000 2.mp4')
})

test('a folder that refuses the write is left without a temporary file', async () => {
  const files = new Set<string>()
  const directory = {
    getFileHandle: async (name: string, options?: { create: boolean }) => {
      if (!options?.create && !files.has(name)) throw new DOMException('missing', 'NotFoundError')
      files.add(name)
      return {
        createWritable: async () => {
          throw new Error('card removed')
        },
      }
    },
    removeEntry: async (name: string) => void files.delete(name),
  } as unknown as FileSystemDirectoryHandle
  await expect(saveToFolder(directory, new File(['movie'], 'a.mp4'), 'a')).rejects.toThrow('card removed')
  expect([...files]).toEqual([])
})

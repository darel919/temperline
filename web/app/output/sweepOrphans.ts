// SPDX-License-Identifier: AGPL-3.0-only

import { outputLock, type TryHold } from '../storage/locks'

const LEFTOVER = /\.mp4(\.partial)?$/
const PARTIAL = /\.partial$/

export async function sweepOrphans(root: FileSystemDirectoryHandle, hold: TryHold): Promise<void> {
  const leftovers: string[] = []
  for await (const [name, handle] of root.entries()) {
    if (handle.kind === 'file' && LEFTOVER.test(name)) leftovers.push(name)
  }
  for (const name of leftovers) {
    const release = await hold(outputLock(name.replace(PARTIAL, '')))
    if (!release) continue
    try {
      await root.removeEntry(name)
    } catch (error) {
      if (!(error instanceof DOMException && error.name === 'NotFoundError')) throw error
    } finally {
      release()
    }
  }
}

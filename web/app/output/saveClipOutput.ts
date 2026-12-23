// SPDX-License-Identifier: AGPL-3.0-only

import { downloadFile } from './downloadFile'
import { readOpfsFile, removeOpfsFile } from './opfs'
import { saveToFolder } from './saveToFolder'

export interface SaveTarget {
  destination: 'folder' | 'download'
  directory: FileSystemDirectoryHandle | null
}

export async function saveClipOutput(opfsPath: string, base: string, target: SaveTarget): Promise<string> {
  const file = await readOpfsFile(opfsPath)
  if (target.destination === 'folder' && target.directory) {
    const savedName = await saveToFolder(target.directory, file, base)
    await removeOpfsFile(opfsPath)
    return savedName
  }
  downloadFile(file, file.name)
  return file.name
}

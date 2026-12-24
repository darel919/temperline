// SPDX-License-Identifier: AGPL-3.0-only

import { folderHasEntry } from './folderEntries'
import { uniqueOutputName } from './outputNames'

async function writeTo(temp: FileSystemFileHandle, source: File): Promise<void> {
  const writable = await temp.createWritable()
  try {
    await writable.write(source)
    await writable.close()
  } catch (error) {
    await writable.abort()
    throw error
  }
}

export async function saveToFolder(directory: FileSystemDirectoryHandle, source: File, base: string): Promise<string> {
  const name = await uniqueOutputName(base, (candidate) => folderHasEntry(directory, candidate))
  const tempName = `.${name}.part`
  const temp = await directory.getFileHandle(tempName, { create: true })
  try {
    await writeTo(temp, source)
  } catch (error) {
    await directory.removeEntry(tempName)
    throw error
  }
  const written = await temp.getFile()
  if (written.size !== source.size) {
    await directory.removeEntry(tempName)
    throw new Error(`The copy to the folder is ${written.size} bytes, expected ${source.size}.`)
  }
  await temp.move(name)
  return name
}

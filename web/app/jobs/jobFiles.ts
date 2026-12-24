// SPDX-License-Identifier: AGPL-3.0-only

export const JOBS_DIRECTORY = 'jobs'

export async function jobsDirectory(): Promise<FileSystemDirectoryHandle> {
  const root = await navigator.storage.getDirectory()
  return root.getDirectoryHandle(JOBS_DIRECTORY, { create: true })
}

export async function readText(directory: FileSystemDirectoryHandle, name: string): Promise<string | null> {
  try {
    const handle = await directory.getFileHandle(name)
    return await (await handle.getFile()).text()
  } catch (error) {
    if (error instanceof DOMException && error.name === 'NotFoundError') return null
    throw error
  }
}

export async function writeWhole(directory: FileSystemDirectoryHandle, name: string, data: FileSystemWriteChunkType): Promise<void> {
  const handle = await directory.getFileHandle(name, { create: true })
  const writable = await handle.createWritable()
  try {
    await writable.write(data)
    await writable.close()
  } catch (error) {
    await writable.abort().catch(() => undefined)
    throw error
  }
}

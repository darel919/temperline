// SPDX-License-Identifier: AGPL-3.0-only

async function parentDirectory(path: string): Promise<{ directory: FileSystemDirectoryHandle; name: string }> {
  const segments = path.split('/').filter((segment) => segment.length > 0)
  const name = segments.pop()
  if (name === undefined) throw new Error('The engine returned an empty output path.')
  let directory = await navigator.storage.getDirectory()
  for (const segment of segments) directory = await directory.getDirectoryHandle(segment)
  return { directory, name }
}

export async function readOpfsFile(path: string): Promise<File> {
  const { directory, name } = await parentDirectory(path)
  const handle = await directory.getFileHandle(name)
  return handle.getFile()
}

export async function removeOpfsFile(path: string): Promise<void> {
  const { directory, name } = await parentDirectory(path)
  await directory.removeEntry(name)
}

export async function opfsRootHasEntry(name: string): Promise<boolean> {
  const root = await navigator.storage.getDirectory()
  for await (const entry of root.keys()) {
    if (entry === name) return true
  }
  return false
}

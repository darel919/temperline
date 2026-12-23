// SPDX-License-Identifier: AGPL-3.0-only

import { isDomError } from '../storage/domErrors'

export async function folderHasEntry(directory: FileSystemDirectoryHandle, name: string): Promise<boolean> {
  try {
    await directory.getFileHandle(name)
    return true
  } catch (error) {
    if (isDomError(error, 'NotFoundError')) return false
    if (isDomError(error, 'TypeMismatchError')) return true
    throw error
  }
}

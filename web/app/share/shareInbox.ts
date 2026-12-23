// SPDX-License-Identifier: AGPL-3.0-only

import { markUndated } from '../clips/recordedAt'

export const SHARE_INBOX = 'temperline-share-inbox'

export async function takeSharedFiles(): Promise<File[]> {
  if (!('caches' in window)) return []
  const inbox = await caches.open(SHARE_INBOX)
  const files: File[] = []
  for (const request of await inbox.keys()) {
    const response = await inbox.match(request)
    if (!response) continue
    const name = decodeURIComponent(new URL(request.url).pathname.split('/').pop() ?? 'shared')
    const blob = await response.blob()
    const file = new File([blob], name, { type: blob.type })
    markUndated(file)
    files.push(file)
    await inbox.delete(request)
  }
  return files
}

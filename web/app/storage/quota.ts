// SPDX-License-Identifier: AGPL-3.0-only

export interface StorageFigures {
  freeBytes: number
  quotaBytes: number
}

export async function readStorageFigures(): Promise<StorageFigures | null> {
  if (!navigator.storage?.estimate) return null
  const estimate = await navigator.storage.estimate()
  if (estimate.quota === undefined || estimate.usage === undefined) return null
  return { freeBytes: Math.max(0, estimate.quota - estimate.usage), quotaBytes: estimate.quota }
}

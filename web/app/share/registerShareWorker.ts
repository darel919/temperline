// SPDX-License-Identifier: AGPL-3.0-only

export async function registerShareWorker(): Promise<void> {
  if (!('serviceWorker' in navigator)) throw new Error('This browser has no service workers, so sharing from Files is off.')
  await navigator.serviceWorker.register('/sw.js', { scope: '/' })
}

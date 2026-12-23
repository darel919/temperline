// SPDX-License-Identifier: AGPL-3.0-only

export async function requestScreenLock(): Promise<WakeLockSentinel | null> {
  if (!('wakeLock' in navigator)) return null
  return navigator.wakeLock.request('screen')
}

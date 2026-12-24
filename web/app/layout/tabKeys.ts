// SPDX-License-Identifier: AGPL-3.0-only

export function tabForKey<T>(tabs: readonly T[], current: T, key: string): T | null {
  const index = tabs.indexOf(current)
  if (key === 'Home') return tabs[0] ?? null
  if (key === 'End') return tabs[tabs.length - 1] ?? null
  const step = key === 'ArrowRight' ? 1 : key === 'ArrowLeft' ? -1 : 0
  if (step === 0 || index < 0) return null
  return tabs[(index + step + tabs.length) % tabs.length] ?? null
}

// SPDX-License-Identifier: AGPL-3.0-only

const MILLISECONDS = 1000

const undated = new WeakSet<File>()

export function markUndated(file: File): void {
  undated.add(file)
}

export function recordedAtOf(file: File): number | null {
  return undated.has(file) ? null : Math.floor(file.lastModified / MILLISECONDS)
}

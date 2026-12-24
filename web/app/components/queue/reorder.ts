// SPDX-License-Identifier: AGPL-3.0-only

export function dropIndex(midpoints: readonly number[], pointer: number, from: number): number {
  const others = midpoints.filter((_, index) => index !== from)
  return others.filter((midpoint) => midpoint < pointer).length
}

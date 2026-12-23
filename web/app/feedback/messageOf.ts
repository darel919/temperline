// SPDX-License-Identifier: AGPL-3.0-only

export function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

// SPDX-License-Identifier: AGPL-3.0-only

export function isDomError(error: unknown, name: string): boolean {
  return error instanceof DOMException && error.name === name
}

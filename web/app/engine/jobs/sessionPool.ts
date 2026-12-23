// SPDX-License-Identifier: AGPL-3.0-only

export interface Freeable {
  free(): void
}

export class SessionPool<S extends Freeable> {
  private readonly sessions = new Map<string, S>()

  constructor(private readonly open: (file: File) => S) {}

  get(file: File): S {
    const key = fileKey(file)
    const found = this.sessions.get(key)
    if (found) return found
    const opened = this.open(file)
    this.sessions.set(key, opened)
    return opened
  }

  release(file: File): void {
    const key = fileKey(file)
    const found = this.sessions.get(key)
    if (!found) return
    this.sessions.delete(key)
    found.free()
  }
}

export function fileKey(file: File): string {
  return JSON.stringify([file.name, file.size, file.lastModified])
}

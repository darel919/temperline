// SPDX-License-Identifier: AGPL-3.0-only

import type { ProxyTrack } from '~/preview/proxyTrack'

export class ProxyShelf {
  private readonly tracks = new Map<string, ProxyTrack>()
  private bytes = 0

  constructor(private readonly budget: number) {}

  put(key: string, track: ProxyTrack): void {
    this.remove(key)
    this.tracks.set(key, track)
    this.bytes += track.bytes
    for (const oldest of this.tracks.keys()) {
      if (this.bytes <= this.budget) break
      this.remove(oldest)
    }
  }

  take(key: string): ProxyTrack | null {
    const track = this.tracks.get(key)
    if (!track) return null
    this.tracks.delete(key)
    this.tracks.set(key, track)
    return track
  }

  private remove(key: string): void {
    this.bytes -= this.tracks.get(key)?.bytes ?? 0
    this.tracks.delete(key)
  }
}

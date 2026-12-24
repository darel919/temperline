// SPDX-License-Identifier: AGPL-3.0-only

import { jobLock, type Release, type TryHold } from '../storage/locks'
import { jobsDirectory, readText, writeWhole } from './jobFiles'
import { parseManifest, type JobManifest } from './jobManifest'

const MANIFEST = 'job.json'

export class JobStore {
  private readonly held = new Map<string, Release>()

  constructor(private readonly hold: TryHold) {}

  async adopt(engine: string): Promise<{ resumable: JobManifest[]; outdated: number }> {
    const jobs = await jobsDirectory()
    const ids: string[] = []
    for await (const [name, handle] of jobs.entries()) {
      if (handle.kind === 'directory') ids.push(name)
    }
    const resumable: JobManifest[] = []
    let outdated = 0
    for (const id of ids) {
      if (!(await this.own(id))) continue
      const manifest = parseManifest(await readText(await jobs.getDirectoryHandle(id), MANIFEST))
      if (manifest?.engine === engine) {
        resumable.push(manifest)
        continue
      }
      if (manifest) outdated += 1
      await this.remove(id)
    }
    return { resumable, outdated }
  }

  async create(manifest: JobManifest): Promise<void> {
    await this.own(manifest.id)
    const jobs = await jobsDirectory()
    const directory = await jobs.getDirectoryHandle(manifest.id, { create: true })
    await writeWhole(directory, MANIFEST, JSON.stringify(manifest))
  }

  async remove(id: string): Promise<void> {
    const jobs = await jobsDirectory()
    try {
      await jobs.removeEntry(id, { recursive: true })
    } catch (error) {
      if (!(error instanceof DOMException && error.name === 'NotFoundError')) throw error
    }
    this.held.get(id)?.()
    this.held.delete(id)
  }

  private async own(id: string): Promise<boolean> {
    if (this.held.has(id)) return true
    const release = await this.hold(jobLock(id))
    if (release) this.held.set(id, release)
    return release !== null
  }
}

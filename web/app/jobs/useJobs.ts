// SPDX-License-Identifier: AGPL-3.0-only

import { shallowRef } from 'vue'
import type { ClipItem } from '~/clips/clipItem'
import { plainCopy } from '~/clips/clipItem'
import type { OutputSettings } from '~/engine/contract'
import { messageOf } from '~/feedback/messageOf'
import { notify } from '~/feedback/notices'
import { sweepOrphans } from '~/output/sweepOrphans'
import { uniqueOutputName } from '~/output/outputNames'
import { opfsRootHasEntry } from '~/output/opfs'
import { outputLock, tryHold, type Release } from '~/storage/locks'
import { ENGINE_ID } from './engineId'
import { createManifest, matchesFile, sameSettings, type JobManifest } from './jobManifest'
import { JobStore } from './jobStore'

export interface PreparedJob {
  id: string | null
  outputName: string
  output: OutputSettings
  recordedAt: number | null
}

export function useJobs() {
  const unfinished = shallowRef<JobManifest[]>([])
  const store = new JobStore(tryHold)
  const names = new Map<string, Release>()

  async function claimName(name: string): Promise<boolean> {
    if (names.has(name)) return false
    const release = await tryHold(outputLock(name))
    if (release) names.set(name, release)
    return release !== null
  }

  async function restore(): Promise<void> {
    try {
      await sweepOrphans(await navigator.storage.getDirectory(), tryHold)
      const { resumable, outdated } = await store.adopt(ENGINE_ID)
      for (const manifest of resumable) await claimName(manifest.outputName)
      unfinished.value = resumable
      if (outdated > 0) notify('Temperline was updated, so unfinished conversions start again.', 'info')
    } catch (error) {
      notify(`Unfinished conversions couldn't be read. ${messageOf(error)}`, 'warning')
    }
  }

  function claim(item: ClipItem): void {
    const manifest = unfinished.value.find((candidate) => matchesFile(candidate, item.file))
    if (!manifest) return
    unfinished.value = unfinished.value.filter((candidate) => candidate !== manifest)
    item.job = manifest
    item.settings = { ...manifest.clip }
    item.recordedAt = manifest.recordedAt
    item.message = 'Unfinished. Convert carries on where it stopped.'
  }

  async function discard(manifest: JobManifest): Promise<void> {
    unfinished.value = unfinished.value.filter((candidate) => candidate.id !== manifest.id)
    await store.remove(manifest.id)
  }

  async function settle(item: ClipItem): Promise<void> {
    const manifest = item.job
    if (!manifest) return
    item.job = null
    await store.remove(manifest.id)
  }

  async function reserveName(base: string): Promise<string> {
    return uniqueOutputName(base, async (name) => (await opfsRootHasEntry(name)) || !(await claimName(name)))
  }

  async function prepare(item: ClipItem, base: string, output: OutputSettings, resumable: boolean): Promise<PreparedJob> {
    const known = item.job
    if (known && resumable && sameSettings(known.clip, item.settings)) {
      await claimName(known.outputName)
      return { id: known.id, outputName: known.outputName, output: known.output, recordedAt: known.recordedAt }
    }
    await settle(item)
    const outputName = await reserveName(base)
    const { recordedAt } = item
    if (!resumable) return { id: null, outputName, output, recordedAt }
    const { name, size, lastModified } = item.file
    const manifest = createManifest({
      engine: ENGINE_ID,
      id: crypto.randomUUID(),
      file: { name, size, lastModified },
      clip: plainCopy(item.settings),
      output,
      outputName,
      recordedAt,
    })
    await store.create(manifest)
    item.job = manifest
    return { id: manifest.id, outputName, output, recordedAt }
  }

  return { unfinished, restore, claim, discard, settle, prepare }
}

export type Jobs = ReturnType<typeof useJobs>

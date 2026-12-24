// SPDX-License-Identifier: AGPL-3.0-only

import { jobsDirectory, readText, writeWhole } from '../../jobs/jobFiles'
import type { CodecName } from '../encoder/protocol'

const CODEC_FILE = 'encoder.txt'
const CHUNK_PREFIX = 'chunk-'
const CODECS: CodecName[] = ['hevc10', 'hevc8', 'h264']

const chunkName = (number: number) => `${CHUNK_PREFIX}${String(number).padStart(5, '0')}.bin`

export class CheckpointStore {
  private constructor(
    private readonly directory: FileSystemDirectoryHandle,
    private readonly chosenCodec: () => CodecName | null,
  ) {}

  static async open(jobId: string, chosenCodec: () => CodecName | null): Promise<CheckpointStore> {
    const jobs = await jobsDirectory()
    return new CheckpointStore(await jobs.getDirectoryHandle(jobId, { create: true }), chosenCodec)
  }

  static async codecOf(jobId: string): Promise<CodecName | null> {
    const store = await CheckpointStore.open(jobId, () => null)
    const text = await readText(store.directory, CODEC_FILE)
    return CODECS.find((codec) => codec === text) ?? null
  }

  async load(number: number): Promise<Uint8Array | undefined> {
    try {
      const handle = await this.directory.getFileHandle(chunkName(number))
      return new Uint8Array(await (await handle.getFile()).arrayBuffer())
    } catch (error) {
      if (error instanceof DOMException && error.name === 'NotFoundError') return undefined
      throw error
    }
  }

  async save(number: number, bytes: Uint8Array<ArrayBuffer>): Promise<void> {
    const codec = this.chosenCodec()
    if (number === 0 && codec) await writeWhole(this.directory, CODEC_FILE, codec)
    await writeWhole(this.directory, chunkName(number), bytes)
  }

  async clear(): Promise<void> {
    const stale: string[] = []
    for await (const name of this.directory.keys()) {
      if (name === CODEC_FILE || name.startsWith(CHUNK_PREFIX)) stale.push(name)
    }
    for (const name of stale) await this.directory.removeEntry(name)
  }
}

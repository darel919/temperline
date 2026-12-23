// SPDX-License-Identifier: AGPL-3.0-only

export class OutputFile {
  private open = true

  private constructor(
    private readonly directory: FileSystemDirectoryHandle,
    private readonly handle: FileSystemFileHandle,
    private readonly access: FileSystemSyncAccessHandle,
    private readonly finalName: string,
  ) {}

  static async create(finalName: string): Promise<OutputFile> {
    const directory = await navigator.storage.getDirectory()
    const handle = await directory.getFileHandle(`${finalName}.partial`, { create: true })
    const access = await handle.createSyncAccessHandle()
    access.truncate(0)
    return new OutputFile(directory, handle, access, finalName)
  }

  write(offset: number, bytes: Uint8Array): number {
    return this.access.write(bytes, { at: offset })
  }

  read(offset: number, buffer: Uint8Array): number {
    return this.access.read(buffer, { at: offset })
  }

  byteLength(): number {
    return this.access.getSize()
  }

  async commit(): Promise<void> {
    this.access.flush()
    this.close()
    if (!('move' in this.handle)) throw new Error('This browser cannot rename files in its private storage.')
    await this.handle.move(this.finalName)
  }

  async discard(): Promise<void> {
    this.close()
    await this.directory.removeEntry(`${this.finalName}.partial`)
  }

  private close(): void {
    if (!this.open) return
    this.open = false
    this.access.close()
  }
}

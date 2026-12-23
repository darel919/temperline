// SPDX-License-Identifier: AGPL-3.0-only

export class FileSource {
  private readonly reader = new FileReaderSync()

  constructor(private readonly file: File) {}

  byteLength(): number {
    return this.file.size
  }

  read(offset: number, buffer: Uint8Array): number {
    const slice = this.file.slice(offset, offset + buffer.length)
    const bytes = new Uint8Array(this.reader.readAsArrayBuffer(slice))
    buffer.set(bytes)
    return bytes.length
  }
}

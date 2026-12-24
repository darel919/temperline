// SPDX-License-Identifier: AGPL-3.0-only

const EXTENSION = '.mp4'
const MAX_SUFFIX = 9999

export function outputBaseName(fileName: string): string {
  return fileName.replace(/\.[^./\\]+$/, '')
}

export function numberedName(base: string, index: number): string {
  return index === 1 ? `${base}${EXTENSION}` : `${base} ${index}${EXTENSION}`
}

export async function uniqueOutputName(base: string, isTaken: (name: string) => Promise<boolean>): Promise<string> {
  for (let index = 1; index <= MAX_SUFFIX; index += 1) {
    const name = numberedName(base, index)
    if (!(await isTaken(name))) return name
  }
  throw new Error(`No free file name for ${base} after ${MAX_SUFFIX} tries.`)
}

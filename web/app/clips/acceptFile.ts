// SPDX-License-Identifier: AGPL-3.0-only

export const ACCEPTED_EXTENSIONS = ['.mpg', '.mpeg', '.vob', '.mod', '.m2p'] as const

export const ACCEPT_ATTRIBUTE = ACCEPTED_EXTENSIONS.join(',')

export function isAcceptedClip(file: File): boolean {
  const name = file.name.toLowerCase()
  return ACCEPTED_EXTENSIONS.some((extension) => name.endsWith(extension))
}

export function refusedMessage(names: string[]): string {
  const shown = names.slice(0, 3).join(', ')
  const more = names.length > 3 ? ` and ${names.length - 3} more` : ''
  return `Skipped ${shown}${more}. Temperline reads .mpg, .mpeg, .vob, .mod and .m2p files.`
}

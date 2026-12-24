// SPDX-License-Identifier: AGPL-3.0-only

import { readStoredJson, removeStored, writeStoredJson } from '~/storage/localStore'

const KEY_PREFIX = 'temperline.cpuOnlyAcknowledged.'

function keyFor(fingerprint: string): string {
  return KEY_PREFIX + fingerprint
}

export function isCpuOnlyAcknowledged(fingerprint: string): boolean {
  return readStoredJson(keyFor(fingerprint)) === true
}

export function acknowledgeCpuOnly(fingerprint: string): boolean {
  return writeStoredJson(keyFor(fingerprint), true)
}

export function clearCpuOnlyAcknowledgement(fingerprint: string): boolean {
  return removeStored(keyFor(fingerprint))
}

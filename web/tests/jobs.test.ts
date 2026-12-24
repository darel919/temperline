// SPDX-License-Identifier: AGPL-3.0-only

import { expect, test } from 'bun:test'
import { SessionPool } from '../app/engine/jobs/sessionPool'
import { createManifest, matchesFile, parseManifest } from '../app/jobs/jobManifest'
import { isHot } from '../app/keepalive/thermalPressure'

const clip = new File(['data'], '00000.mpg', { lastModified: 5 })

test('a removed clip frees its session and a later use opens a new one', () => {
  let opened = 0
  let freed = 0
  const pool = new SessionPool(() => {
    opened += 1
    return { free: () => void (freed += 1) }
  })
  pool.get(clip)
  pool.get(clip)
  pool.release(clip)
  pool.release(clip)
  pool.get(clip)
  expect([opened, freed]).toEqual([2, 1])
})

test('unfinished work is offered only to the same file', () => {
  const manifest = createManifest({
    engine: 'engine',
    id: 'id',
    file: { name: '00000.mpg', size: 4, lastModified: 5 },
    clip: {} as never,
    output: {} as never,
    outputName: '00000.mp4',
    recordedAt: null,
  })
  const read = parseManifest(JSON.stringify(manifest))!
  expect(matchesFile(read, clip)).toBe(true)
  expect(matchesFile(read, new File(['data'], '00000.mpg', { lastModified: 6 }))).toBe(false)
  expect(parseManifest('{"version":1')).toBeNull()
  expect(parseManifest('{"version":2}')).toBeNull()
})

test('only serious or critical pressure counts as hot', () => {
  expect((['nominal', 'fair', 'serious', 'critical'] as const).map(isHot)).toEqual([false, false, true, true])
})

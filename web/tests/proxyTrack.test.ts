// SPDX-License-Identifier: AGPL-3.0-only

import { expect, test } from 'bun:test'
import { ProxyTrack } from '../app/preview/proxyTrack'

function chunk(seconds: number, keyframe: boolean) {
  return { seconds, keyframe, data: new Uint8Array(10) }
}

test('finds the picture and its keyframe while the preview is still being made', () => {
  const track = new ProxyTrack(1024, 288)
  expect(track.covers(0)).toBe(false)
  track.add([chunk(0, true), chunk(0.02, false), chunk(0.04, true), chunk(0.06, false)])
  expect(track.indexAt(0.05)).toBe(2)
  expect(track.keyIndexBefore(track.indexAt(0.06))).toBe(2)
  expect(track.covers(0.06)).toBe(true)
  expect(track.covers(1)).toBe(false)
  track.complete = true
  expect(track.covers(1)).toBe(true)
})

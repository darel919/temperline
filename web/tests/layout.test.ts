// SPDX-License-Identifier: AGPL-3.0-only

import { expect, test } from 'bun:test'
import { headline } from '../app/feedback/clipEntries'
import { dropIndex } from '../app/components/queue/reorder'
import { tabForKey } from '../app/layout/tabKeys'

test('a dragged clip lands where the pointer passed its neighbours', () => {
  const midpoints = [50, 150, 250]
  expect([dropIndex(midpoints, 10, 2), dropIndex(midpoints, 200, 0), dropIndex(midpoints, 260, 0), dropIndex(midpoints, 150, 1)]).toEqual([0, 1, 2, 1])
})

test('tab arrows wrap and other keys are left alone', () => {
  const tabs = ['clips', 'adjust', 'output'] as const
  expect([tabForKey(tabs, 'output', 'ArrowRight'), tabForKey(tabs, 'clips', 'ArrowLeft'), tabForKey(tabs, 'clips', 'Tab')]).toEqual(['clips', 'output', null])
})

test('the header announces ready files before other messages', () => {
  const ready = (name: string) => ({ key: name, clip: {} as never, title: `${name} is ready`, detail: null, ready: true })
  expect([headline([ready('a'), ready('b')], 'Hot.'), headline([ready('a')], 'Hot.'), headline([], 'Hot.'), headline([], null)]).toEqual([
    '2 files are ready',
    'a is ready',
    'Hot.',
    null,
  ])
})

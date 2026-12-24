// SPDX-License-Identifier: AGPL-3.0-only

import { expect, test } from 'bun:test'
import { JobSignal } from '../app/engine/jobSignal'

test('polling a paused job repeatedly pauses and resumes it once', async () => {
  const signal = new JobSignal()
  const calls = { pause: 0, resume: 0, cancel: 0 }
  const job = {
    pause: () => void calls.pause++,
    resume: () => void calls.resume++,
    cancel: () => void calls.cancel++,
  }
  signal.send('pause')
  signal.apply(job)
  signal.apply(job)
  signal.apply(job)
  signal.send('resume')
  await new Promise((resolve) => setTimeout(resolve, 20))
  expect(calls).toEqual({ pause: 1, resume: 1, cancel: 0 })
  signal.send('cancel')
  signal.apply(job)
  expect(calls.cancel).toBe(1)
})

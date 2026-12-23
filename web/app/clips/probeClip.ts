// SPDX-License-Identifier: AGPL-3.0-only

import { runEngineJob } from '~/conversion/engineJob'
import type { ClipItem } from '~/clips/clipItem'
import { messageOf } from '~/feedback/messageOf'

export async function probeClip(item: ClipItem): Promise<void> {
  try {
    const outcome = await runEngineJob({ type: 'probe', id: crypto.randomUUID(), file: item.file })
    if (outcome.type === 'probed') {
      item.facts = outcome.facts
      item.status = 'ready'
      return
    }
    item.status = 'unreadable'
    item.message = outcome.type === 'failed' ? outcome.message : 'The engine did not return the clip details.'
  } catch (error) {
    item.status = 'unreadable'
    item.message = messageOf(error)
  }
}

// SPDX-License-Identifier: AGPL-3.0-only

import { messageOf } from '~/feedback/messageOf'
import { notify } from '~/feedback/notices'
import { startNetworkLog } from '~/network/networkLog'
import { registerShareWorker } from '~/share/registerShareWorker'
import { takeSharedFiles } from '~/share/shareInbox'
import type { Workspace } from '~/workspace/useWorkspace'

export async function startWorkspace(workspace: Workspace): Promise<void> {
  startNetworkLog()
  registerShareWorker().catch((error: unknown) => notify(`Sharing from Files is off. ${messageOf(error)}`, 'warning'))
  await workspace.device.refresh().catch((error: unknown) => notify(`This device couldn't be checked. ${messageOf(error)}`, 'error'))
  await workspace.folder.restore()
  await workspace.jobs.restore()
  if (!window.crossOriginIsolated) notify('Running on one thread. This site is not cross-origin isolated.', 'warning')
  const shared = await takeSharedFiles().catch((error: unknown) => {
    notify(`Shared files couldn't be read. ${messageOf(error)}`, 'warning')
    return []
  })
  if (shared.length > 0) await workspace.queue.addFiles(shared)
}

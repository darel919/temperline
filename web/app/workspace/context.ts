// SPDX-License-Identifier: AGPL-3.0-only

import { inject, provide, type InjectionKey } from 'vue'
import type { Workspace } from '~/workspace/useWorkspace'

const WORKSPACE_KEY: InjectionKey<Workspace> = Symbol('workspace')

export function provideWorkspace(workspace: Workspace): void {
  provide(WORKSPACE_KEY, workspace)
}

export function useWorkspaceContext(): Workspace {
  const workspace = inject(WORKSPACE_KEY)
  if (!workspace) throw new Error('The workspace is not provided.')
  return workspace
}

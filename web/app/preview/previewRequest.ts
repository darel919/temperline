// SPDX-License-Identifier: AGPL-3.0-only

import type { ClipItem } from '~/clips/clipItem'
import { plainCopy } from '~/clips/clipItem'
import type { OutputSettings } from '~/engine/contract'
import { runEngineJob, type JobOutcome } from '~/conversion/engineJob'

export interface PreviewInput {
  clip: ClipItem
  output: OutputSettings
  atSeconds: number
  fullQuality: boolean
  id: string
}

export function requestPreviewFrame(input: PreviewInput): Promise<JobOutcome> {
  return runEngineJob({
    type: 'preview',
    id: input.id,
    file: input.clip.file,
    clip: plainCopy(input.clip.settings),
    output: plainCopy(input.output),
    atSeconds: input.atSeconds,
    fullQuality: input.fullQuality,
  })
}

// SPDX-License-Identifier: AGPL-3.0-only

import type { Picture } from '../generated/temperline_wasm'
import type { WorkerRequest } from '../contract'
import { colourSpace } from '../encoder/pixels'
import { forcedPath } from '../forcedPath'
import { clipOptions, outputOptions } from './options'
import { sessionFor } from './sessions'

type PreviewRequest = Extract<WorkerRequest, { type: 'preview' }>

async function bitmapOf(picture: Picture | undefined, pal: boolean): Promise<ImageBitmap> {
  if (!picture) throw new Error('The engine returned no picture.')
  const { luma, chroma } = picture
  const data = new Uint8Array(luma.length + chroma.length)
  data.set(luma, 0)
  data.set(chroma, luma.length)
  const { width, height } = picture
  picture.free()
  const frame = new VideoFrame(data, {
    format: 'NV12',
    codedWidth: width,
    codedHeight: height,
    timestamp: 0,
    colorSpace: colourSpace(pal),
  })
  try {
    return await createImageBitmap(frame)
  } finally {
    frame.close()
  }
}

export async function renderPreview(request: PreviewRequest): Promise<{ before: ImageBitmap; after: ImageBitmap }> {
  const session = sessionFor(request.file)
  const facts = await session.facts()
  const pal = facts.rateNumerator === 25
  facts.free()
  const result = await session.preview(
    clipOptions(request.clip),
    outputOptions(request.output, 'hevc'),
    request.atSeconds,
    request.fullQuality,
    forcedPath(),
  )
  try {
    const [before, after] = await Promise.all([bitmapOf(result.takeBefore(), pal), bitmapOf(result.takeAfter(), pal)])
    return { before, after }
  } finally {
    result.free()
  }
}

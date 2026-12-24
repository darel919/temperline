// SPDX-License-Identifier: AGPL-3.0-only

export interface Still {
  source: ImageBitmap | VideoFrame
  left: number
  width: number
  height: number
}

export function wholeStill(bitmap: ImageBitmap): Still {
  return { source: bitmap, left: 0, width: bitmap.width, height: bitmap.height }
}

export function closeStills(...stills: (Still | null | undefined)[]): void {
  for (const still of stills) still?.source.close()
}

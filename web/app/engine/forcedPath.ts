// SPDX-License-Identifier: AGPL-3.0-only

import { FilterPath as EnginePath } from './generated/temperline_wasm'
import type { FilterPath } from './contract'

const PATHS: Record<FilterPath, EnginePath> = {
  webgpu: EnginePath.WebGpu,
  webgl2: EnginePath.WebGl2,
  cpu: EnginePath.Cpu,
}

function isFilterPath(value: string): value is FilterPath {
  return value in PATHS
}

export function forcedPath(): EnginePath | undefined {
  const value = self.name
  return isFilterPath(value) ? PATHS[value] : undefined
}

export function pathName(path: EnginePath): FilterPath {
  if (path === EnginePath.WebGpu) return 'webgpu'
  return path === EnginePath.WebGl2 ? 'webgl2' : 'cpu'
}

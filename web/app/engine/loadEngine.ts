// SPDX-License-Identifier: AGPL-3.0-only

import init from './generated/temperline_wasm'

let loading: Promise<unknown> | null = null

export async function loadEngine(): Promise<void> {
  loading ??= init().catch((error: unknown) => {
    loading = null
    throw error
  })
  await loading
}

// SPDX-License-Identifier: AGPL-3.0-only

import { ref, shallowRef } from 'vue'
import type { ConversionReport } from '~/engine/contract'
import { runBenchmark } from '~/device/benchmark'
import { messageOf } from '~/feedback/messageOf'
import { notify } from '~/feedback/notices'

export function useBenchmark() {
  const running = ref(false)
  const result = shallowRef<ConversionReport | null>(null)

  async function run(): Promise<void> {
    if (running.value) return
    running.value = true
    result.value = null
    try {
      result.value = await runBenchmark()
    } catch (error) {
      notify(`The speed test failed. ${messageOf(error)}`, 'error')
    } finally {
      running.value = false
    }
  }

  return { running, result, run }
}

// SPDX-License-Identifier: AGPL-3.0-only

import { computed, shallowRef } from 'vue'
import type { DeviceReport } from '~/engine/contract'
import { detectDevice } from '~/device/detectDevice'
import { tierOf, tierLabel } from '~/device/tier'

export function useDeviceProfile() {
  const report = shallowRef<DeviceReport | null>(null)
  const tier = computed(() => (report.value ? tierOf(report.value) : null))
  const label = computed(() => (report.value ? tierLabel(report.value) : 'Checking device'))

  async function refresh(): Promise<void> {
    report.value = await detectDevice()
  }

  return { report, tier, label, refresh }
}

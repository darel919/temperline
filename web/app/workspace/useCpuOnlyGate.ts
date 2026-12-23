// SPDX-License-Identifier: AGPL-3.0-only

import { ref, watch, type Ref } from 'vue'
import type { DeviceReport } from '~/engine/contract'
import { deviceFingerprint } from '~/device/fingerprint'
import {
  acknowledgeCpuOnly,
  clearCpuOnlyAcknowledgement,
  isCpuOnlyAcknowledged,
} from '~/device/cpuAcknowledgement'
import { notify } from '~/feedback/notices'

export function useCpuOnlyGate(device: Ref<DeviceReport | null>) {
  const open = ref(false)
  const acknowledged = ref(false)
  let resolveDecision: ((proceed: boolean) => void) | null = null

  watch(device, (report) => {
    acknowledged.value = report ? isCpuOnlyAcknowledged(deviceFingerprint(report)) : false
  })

  function confirm(): Promise<boolean> {
    open.value = true
    return new Promise((resolve) => {
      resolveDecision = resolve
    })
  }

  function settle(proceed: boolean): void {
    open.value = false
    resolveDecision?.(proceed)
    resolveDecision = null
  }

  function proceed(remember: boolean): void {
    const report = device.value
    if (remember && report) {
      if (acknowledgeCpuOnly(deviceFingerprint(report))) acknowledged.value = true
      else notify("This choice couldn't be saved on this device.", 'warning')
    }
    settle(true)
  }

  function cancel(): void {
    settle(false)
  }

  function clearAcknowledgement(): void {
    const report = device.value
    if (!report) return
    if (clearCpuOnlyAcknowledgement(deviceFingerprint(report))) acknowledged.value = false
    else notify("The CPU-only warning couldn't be reset on this device.", 'warning')
  }

  return { open, acknowledged, confirm, proceed, cancel, clearAcknowledgement }
}

export type CpuOnlyGate = ReturnType<typeof useCpuOnlyGate>

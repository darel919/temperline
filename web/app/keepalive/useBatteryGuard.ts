// SPDX-License-Identifier: AGPL-3.0-only

import { onUnmounted, watch, type Ref } from 'vue'
import { notify } from '~/feedback/notices'
import { messageOf } from '~/feedback/messageOf'
import { watchBattery, type BatteryHandlers } from '~/keepalive/batteryGuard'

export interface BatteryGuardOptions extends BatteryHandlers {
  active: Ref<boolean>
}

export function useBatteryGuard(options: BatteryGuardOptions): void {
  let detach: (() => void) | null = null
  let generation = 0

  async function attach(current: number): Promise<void> {
    try {
      const stop = await watchBattery(options)
      if (current === generation) detach = stop
      else stop()
    } catch (error) {
      notify(`The battery guard couldn't start: ${messageOf(error)}`, 'warning')
    }
  }

  function detachCurrent(): void {
    detach?.()
    detach = null
  }

  watch(options.active, (active) => {
    generation += 1
    detachCurrent()
    if (active) void attach(generation)
  })
  onUnmounted(detachCurrent)
}

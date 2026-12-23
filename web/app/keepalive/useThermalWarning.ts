// SPDX-License-Identifier: AGPL-3.0-only

import { onUnmounted, ref, watch, type Ref } from 'vue'
import { isHot, watchPressure } from '~/keepalive/thermalPressure'

export function useThermalWarning(active: Ref<boolean>): Ref<boolean> {
  const hot = ref(false)
  let detach: (() => void) | null = null
  let generation = 0

  async function attach(current: number): Promise<void> {
    const stop = await watchPressure((state) => {
      hot.value = isHot(state)
    }).catch(() => () => undefined)
    if (current === generation) detach = stop
    else stop()
  }

  function detachCurrent(): void {
    detach?.()
    detach = null
    hot.value = false
  }

  watch(active, (running) => {
    generation += 1
    detachCurrent()
    if (running) void attach(generation)
  })
  onUnmounted(detachCurrent)
  return hot
}

// SPDX-License-Identifier: AGPL-3.0-only

import { onMounted, onUnmounted, ref, watch, type Ref } from 'vue'
import { notify } from '~/feedback/notices'
import { requestScreenLock } from '~/keepalive/wakeLock'

export const HIDDEN_PAUSE_MS = 30_000

export interface KeepAliveOptions {
  running: Ref<boolean>
  keepAwake: Ref<boolean>
  onHiddenTooLong: () => void
  onVisibleAgain: () => void
}

export function useJobKeepAlive(options: KeepAliveOptions): void {
  let lock: WakeLockSentinel | null = null
  let hiddenTimer: ReturnType<typeof setTimeout> | null = null
  const visible = ref(document.visibilityState === 'visible')

  function isVisible(): boolean {
    return document.visibilityState === 'visible'
  }

  async function syncLock(): Promise<void> {
    const wanted = options.running.value && options.keepAwake.value && visible.value
    if (!wanted) {
      await lock?.release()
      lock = null
      return
    }
    if (lock && !lock.released) return
    try {
      lock = await requestScreenLock()
    } catch (error) {
      notify(`The screen couldn't be kept awake: ${error instanceof Error ? error.message : String(error)}`, 'warning')
    }
  }

  function clearHiddenTimer(): void {
    if (hiddenTimer !== null) clearTimeout(hiddenTimer)
    hiddenTimer = null
  }

  function onVisibilityChange(): void {
    visible.value = isVisible()
    if (visible.value) {
      clearHiddenTimer()
      void syncLock()
      options.onVisibleAgain()
      return
    }
    if (options.running.value) hiddenTimer = setTimeout(options.onHiddenTooLong, HIDDEN_PAUSE_MS)
  }

  function onBeforeUnload(event: BeforeUnloadEvent): void {
    event.preventDefault()
  }

  watch([options.running, options.keepAwake], () => void syncLock())
  watch(options.running, (running) => {
    clearHiddenTimer()
    if (running) window.addEventListener('beforeunload', onBeforeUnload)
    else window.removeEventListener('beforeunload', onBeforeUnload)
  })

  onMounted(() => document.addEventListener('visibilitychange', onVisibilityChange))
  onUnmounted(() => {
    document.removeEventListener('visibilitychange', onVisibilityChange)
    window.removeEventListener('beforeunload', onBeforeUnload)
    clearHiddenTimer()
    void lock?.release()
  })
}

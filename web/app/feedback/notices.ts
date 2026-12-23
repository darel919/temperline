// SPDX-License-Identifier: AGPL-3.0-only

import { reactive, ref, type Ref } from 'vue'

export type ToastTone = 'info' | 'warning' | 'error'

export interface Toast {
  id: number
  message: string
  tone: ToastTone
}

export interface BlockingNotice {
  title: string
  body: string[]
}

const TOAST_LIFETIME_MS = 6000
const MAX_TOASTS = 4

const toasts = reactive<Toast[]>([])
const blocking: Ref<BlockingNotice | null> = ref(null)
let nextToastId = 1

export function useToasts(): Toast[] {
  return toasts
}

export function dismissToast(id: number): void {
  const index = toasts.findIndex((toast) => toast.id === id)
  if (index >= 0) toasts.splice(index, 1)
}

export function notify(message: string, tone: ToastTone = 'info'): void {
  if (toasts.some((toast) => toast.message === message)) return
  const id = nextToastId
  nextToastId += 1
  toasts.push({ id, message, tone })
  if (toasts.length > MAX_TOASTS) toasts.shift()
  setTimeout(() => dismissToast(id), TOAST_LIFETIME_MS)
}

export function useBlockingNotice(): Ref<BlockingNotice | null> {
  return blocking
}

export function showBlocking(title: string, body: string[]): void {
  blocking.value = { title, body }
}

export function closeBlocking(): void {
  blocking.value = null
}

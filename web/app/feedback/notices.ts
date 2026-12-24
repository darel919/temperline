// SPDX-License-Identifier: AGPL-3.0-only

import { reactive, ref, type Ref } from 'vue'

export type NoticeTone = 'info' | 'warning' | 'error'

export interface Notice {
  id: number
  message: string
  tone: NoticeTone
}

export interface BlockingNotice {
  title: string
  body: string[]
}

const MAX_NOTICES = 20

const notices = reactive<Notice[]>([])
const blocking: Ref<BlockingNotice | null> = ref(null)
let nextNoticeId = 1

export function useNotices(): Notice[] {
  return notices
}

export function dismissNotice(id: number): void {
  const index = notices.findIndex((notice) => notice.id === id)
  if (index >= 0) notices.splice(index, 1)
}

export function notify(message: string, tone: NoticeTone = 'info'): void {
  const repeated = notices.find((notice) => notice.message === message)
  if (repeated) dismissNotice(repeated.id)
  notices.unshift({ id: nextNoticeId, message, tone })
  nextNoticeId += 1
  if (notices.length > MAX_NOTICES) notices.pop()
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

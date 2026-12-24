// SPDX-License-Identifier: AGPL-3.0-only

import { inject, provide, ref, type InjectionKey, type Ref } from 'vue'
import { messageOf } from '~/feedback/messageOf'
import { notify } from '~/feedback/notices'
import type { ClipQueue } from '~/clips/useClipQueue'

export interface ClipIntake {
  input: Ref<HTMLInputElement | null>
  dragging: Ref<boolean>
  add: (files: FileList | null | undefined) => Promise<void>
  choose: () => void
  onDragOver: (event: DragEvent) => void
  onDragLeave: (event: DragEvent) => void
  onDrop: (event: DragEvent) => void
}

const INTAKE_KEY: InjectionKey<ClipIntake> = Symbol('clip-intake')

function carriesFiles(event: DragEvent): boolean {
  return event.dataTransfer?.types.includes('Files') ?? false
}

export function provideClipIntake(queue: ClipQueue): ClipIntake {
  const input = ref<HTMLInputElement | null>(null)
  const dragging = ref(false)

  async function add(files: FileList | null | undefined): Promise<void> {
    if (!files || files.length === 0) return
    try {
      await queue.addFiles(Array.from(files))
    } catch (error) {
      notify(`The clips couldn't be added. ${messageOf(error)}`, 'error')
    }
  }

  function onDragOver(event: DragEvent): void {
    if (!carriesFiles(event)) return
    event.preventDefault()
    dragging.value = true
  }

  function onDragLeave(event: DragEvent): void {
    const next = event.relatedTarget
    if (next instanceof Node && (event.currentTarget as Node).contains(next)) return
    dragging.value = false
  }

  function onDrop(event: DragEvent): void {
    if (!carriesFiles(event)) return
    event.preventDefault()
    dragging.value = false
    void add(event.dataTransfer?.files)
  }

  const intake = { input, dragging, add, choose: () => input.value?.click(), onDragOver, onDragLeave, onDrop }
  provide(INTAKE_KEY, intake)
  return intake
}

export function useClipIntake(): ClipIntake {
  const intake = inject(INTAKE_KEY)
  if (!intake) throw new Error('The clip intake is not provided.')
  return intake
}

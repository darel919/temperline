<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { ref, useId, watch, nextTick } from 'vue'

const props = withDefaults(defineProps<{
  open: boolean
  title: string
  fullscreen?: boolean
}>(), { fullscreen: false })

const emit = defineEmits<{ close: [] }>()

const dialog = ref<HTMLDialogElement | null>(null)
const titleId = useId()
let opener: HTMLElement | null = null

watch(
  () => props.open,
  async (open) => {
    const element = dialog.value
    if (!element) return
    if (open && !element.open) {
      opener = document.activeElement instanceof HTMLElement ? document.activeElement : null
      element.showModal()
      await nextTick()
      element.querySelector<HTMLElement>('[data-autofocus]')?.focus({ preventScroll: true })
      element.querySelector('.app-dialog__inner')?.scrollTo(0, 0)
    } else if (!open && element.open) {
      element.close()
    }
  },
  { flush: 'post' },
)

function onNativeClose(): void {
  opener?.focus()
  opener = null
  emit('close')
}

function onCancel(event: Event): void {
  event.preventDefault()
  emit('close')
}
</script>

<template>
  <dialog
    ref="dialog"
    class="app-dialog"
    :class="{ 'app-dialog--fullscreen': fullscreen }"
    :aria-labelledby="titleId"
    @close="onNativeClose"
    @cancel="onCancel"
  >
    <div class="app-dialog__inner">
      <header class="app-dialog__header">
        <h2 :id="titleId">{{ title }}</h2>
      </header>
      <slot />
    </div>
  </dialog>
</template>

<style scoped>
.app-dialog {
  width: min(36rem, calc(100vw - 2rem));
  max-height: calc(100dvh - 2rem);
  padding: 0;
  overflow: hidden;
  border: 1px solid var(--border);
  border-radius: var(--radius-large);
  background: var(--surface);
  color: var(--text);
  box-shadow: 0 24px 64px rgb(0 0 0 / 0.4);
  overscroll-behavior: contain;
}

.app-dialog::backdrop {
  background: rgb(0 0 0 / 0.6);
}

.app-dialog--fullscreen {
  width: 100vw;
  max-width: none;
  height: 100dvh;
  max-height: none;
  border: 0;
  border-radius: 0;
}

.app-dialog__inner {
  display: flex;
  flex-direction: column;
  gap: 1rem;
  max-height: inherit;
  padding: 1.25rem;
  overflow: auto;
}

.app-dialog__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 1rem;
}
.app-dialog[open] {
  animation: rise 0.2s ease-out;
}

@keyframes rise {
  from {
    opacity: 0;
    transform: translateY(0.75rem);
  }
}

@media (max-width: 599px) {
  .app-dialog:not(.app-dialog--fullscreen) {
    width: 100vw;
    max-width: none;
    max-height: 88dvh;
    margin: auto 0 0;
    border-width: 1px 0 0;
    border-radius: var(--radius-large) var(--radius-large) 0 0;
  }

  .app-dialog__inner {
    padding-bottom: calc(1.25rem + env(safe-area-inset-bottom));
  }
}
</style>

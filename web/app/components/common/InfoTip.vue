<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { useId, useTemplateRef } from 'vue'
import AppIcon from '~/components/common/AppIcon.vue'

defineProps<{ about: string; text: string }>()

const id = useId()
const trigger = useTemplateRef<HTMLButtonElement>('trigger')
const bubble = useTemplateRef<HTMLDivElement>('bubble')
const GAP = 8

function place(event: Event): void {
  const element = bubble.value
  const anchor = trigger.value?.getBoundingClientRect()
  if (!element || !anchor || (event as ToggleEvent).newState !== 'open') return
  const { offsetWidth: width, offsetHeight: height } = element
  const below = anchor.bottom + GAP
  const top = below + height <= window.innerHeight ? below : anchor.top - height - GAP
  element.style.left = `${Math.max(GAP, Math.min(anchor.right - width, window.innerWidth - width - GAP))}px`
  element.style.top = `${Math.max(GAP, top)}px`
}
</script>

<template>
  <button ref="trigger" type="button" class="btn btn--quiet btn--icon tip" :popovertarget="id" :aria-label="`About ${about}`">
    <AppIcon name="info" />
  </button>
  <div :id="id" ref="bubble" class="bubble" popover @toggle="place">{{ text }}</div>
</template>

<style scoped>
.tip {
  flex: none;
  color: var(--text-muted);
}

.bubble {
  position: fixed;
  inset: auto;
  width: max-content;
  max-width: min(17rem, calc(100vw - 1rem));
  margin: 0;
  padding: 0.75rem 0.9rem;
  border: 1px solid var(--control-border);
  border-radius: var(--radius);
  background: var(--surface);
  color: var(--text);
  box-shadow: 0 10px 30px rgb(0 0 0 / 0.35);
  font-size: 0.85rem;
  font-weight: 400;
}
</style>

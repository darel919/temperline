<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { dismissToast, useToasts } from '~/feedback/notices'

const toasts = useToasts()
</script>

<template>
  <div class="toast-region" aria-live="polite" aria-label="Notifications">
    <div v-for="toast in toasts" :key="toast.id" class="toast" :class="`toast--${toast.tone}`">
      <p class="toast__message">{{ toast.message }}</p>
      <button type="button" class="toast__dismiss" @click="dismissToast(toast.id)">Dismiss</button>
    </div>
  </div>
</template>

<style scoped>
.toast-region {
  position: fixed;
  left: 50%;
  bottom: 6.5rem;
  z-index: 50;
  display: grid;
  gap: 0.5rem;
  width: min(34rem, calc(100vw - 1.5rem));
  transform: translateX(-50%);
  pointer-events: none;
}

.toast {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  padding: 0.6rem 0.75rem 0.6rem 1rem;
  border: 1px solid var(--border);
  border-left-width: 5px;
  border-radius: var(--radius);
  background: var(--surface);
  color: var(--text);
  box-shadow: 0 8px 24px rgb(0 0 0 / 0.2);
  pointer-events: auto;
}

.toast--warning {
  border-left-color: var(--warning);
}

.toast--error {
  border-left-color: var(--danger);
}

.toast--info {
  border-left-color: var(--accent);
}

.toast__message {
  flex: 1;
  font-size: 0.95rem;
}

.toast__dismiss {
  min-height: var(--target);
  min-width: var(--target);
  padding: 0 0.6rem;
  border: 0;
  background: none;
  color: var(--text);
  font: inherit;
  text-decoration: underline;
  cursor: pointer;
}
</style>

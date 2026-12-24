<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import InfoTip from '~/components/common/InfoTip.vue'

defineProps<{
  modelValue: boolean
  label: string
  description?: string
}>()

const emit = defineEmits<{ 'update:modelValue': [value: boolean] }>()
</script>

<template>
  <div class="switch-field">
    <slot name="label"><span class="switch-field__label">{{ label }}</span></slot>
    <InfoTip v-if="description" :about="label" :text="description" />
    <button
      type="button"
      role="switch"
      class="switch"
      :aria-checked="modelValue"
      :aria-label="label"
      @click="emit('update:modelValue', !modelValue)"
    >
      <span class="switch__thumb" />
    </button>
  </div>
</template>

<style scoped>
.switch-field {
  display: flex;
  align-items: center;
  gap: 0.25rem;
  min-height: var(--target);
}

.switch-field > :first-child {
  flex: 1;
  min-width: 0;
}

.switch-field__label {
  font-weight: 650;
}

.switch {
  position: relative;
  flex: none;
  width: 3.25rem;
  height: var(--target);
  padding: 0;
  border: 0;
  background: none;
  cursor: pointer;
}

.switch::before {
  content: '';
  position: absolute;
  top: 50%;
  right: 0;
  left: 0;
  height: 1.6rem;
  border: 1px solid var(--control-border);
  border-radius: 999px;
  background: var(--surface-raised);
  transform: translateY(-50%);
}

.switch[aria-checked='true']::before {
  border-color: var(--fill);
  background: var(--fill);
}

.switch__thumb {
  position: absolute;
  top: 50%;
  left: 0.2rem;
  width: 1.2rem;
  height: 1.2rem;
  border-radius: 50%;
  background: var(--text-muted);
  transform: translateY(-50%);
  transition: transform 0.15s ease;
}

.switch[aria-checked='true'] .switch__thumb {
  background: var(--fill-text);
  transform: translate(1.65rem, -50%);
}
</style>

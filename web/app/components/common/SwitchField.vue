<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { useId } from 'vue'

defineProps<{
  modelValue: boolean
  label: string
  description?: string
}>()

const emit = defineEmits<{ 'update:modelValue': [value: boolean] }>()

const descriptionId = useId()
</script>

<template>
  <div class="switch-field">
    <div class="switch-field__text">
      <span class="switch-field__label">{{ label }}</span>
      <span v-if="description" :id="descriptionId" class="muted switch-field__description">{{ description }}</span>
    </div>
    <button
      type="button"
      role="switch"
      class="switch"
      :aria-checked="modelValue"
      :aria-label="label"
      :aria-describedby="description ? descriptionId : undefined"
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
  justify-content: space-between;
  gap: 1rem;
  min-height: 2.75rem;
}

.switch-field__text {
  display: grid;
  gap: 0.15rem;
}

.switch-field__label {
  font-weight: 600;
}

.switch-field__description {
  font-size: 0.875rem;
}

.switch {
  position: relative;
  flex: none;
  width: 3.25rem;
  height: 2.75rem;
  padding: 0;
  border: 0;
  background: none;
  cursor: pointer;
}

.switch::before {
  content: '';
  position: absolute;
  top: 50%;
  left: 0;
  right: 0;
  height: 1.6rem;
  transform: translateY(-50%);
  border-radius: 999px;
  background: var(--surface-raised);
  border: 1px solid var(--border);
}

.switch[aria-checked='true']::before {
  background: var(--accent);
  border-color: var(--accent);
}

.switch__thumb {
  position: absolute;
  top: 50%;
  left: 0.2rem;
  width: 1.2rem;
  height: 1.2rem;
  transform: translateY(-50%);
  border-radius: 50%;
  background: var(--surface);
  transition: transform 0.15s ease;
}

.switch[aria-checked='true'] .switch__thumb {
  transform: translate(1.4rem, -50%);
  background: var(--accent-text);
}
</style>

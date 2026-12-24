<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts" generic="T extends string">
import { useId } from 'vue'

defineProps<{
  legend: string
  modelValue: T
  options: { value: T; label: string; disabled?: boolean }[]
  disabled?: boolean
  hideLegend?: boolean
}>()

const emit = defineEmits<{ 'update:modelValue': [value: T] }>()

const name = useId()
</script>

<template>
  <fieldset class="segmented" :disabled="disabled">
    <legend :class="{ 'sr-only': hideLegend }">{{ legend }}</legend>
    <div class="segmented__track">
      <label v-for="option in options" :key="option.value" class="segmented__option">
        <input
          class="sr-only"
          type="radio"
          :name="name"
          :value="option.value"
          :checked="modelValue === option.value"
          :disabled="option.disabled"
          @change="emit('update:modelValue', option.value)"
        />
        <span>{{ option.label }}</span>
      </label>
    </div>
  </fieldset>
</template>

<style scoped>
.segmented {
  min-width: 0;
  margin: 0;
  padding: 0;
  border: 0;
}

.segmented legend {
  margin-bottom: 0.3rem;
  padding: 0;
  color: var(--text-muted);
  font-size: 0.8rem;
  font-weight: 600;
}

.segmented__track {
  display: flex;
  flex-wrap: wrap;
  gap: 2px;
  padding: 3px;
  border-radius: calc(var(--radius) + 3px);
  background: var(--surface-raised);
}

.segmented__option {
  display: flex;
  flex: auto;
}

.segmented__option span {
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: center;
  min-height: var(--target);
  padding: 0 0.6rem;
  text-align: center;
  border-radius: var(--radius);
  color: var(--text-muted);
  font-weight: 600;
  cursor: pointer;
}

.segmented__option input:checked + span {
  background: var(--surface-pressed);
  color: var(--text);
  box-shadow: 0 1px 3px rgb(0 0 0 / 0.2);
}

.segmented__option input:focus-visible + span {
  outline: 3px solid var(--accent);
}

.segmented__option input:disabled + span,
.segmented:disabled .segmented__option span {
  cursor: default;
  opacity: 0.45;
}

@media (forced-colors: active) {
  .segmented__option input:checked + span {
    outline: 2px solid Highlight;
  }
}
</style>

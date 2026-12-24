<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { useId } from 'vue'

const props = defineProps<{
  label: string
  value: number
  min: number
  max: number
  reset: number
  signed?: boolean
  disabled?: boolean
}>()

const emit = defineEmits<{ change: [value: number] }>()

const id = useId()

function display(): string {
  const rounded = Math.round(props.value)
  return `${props.signed && rounded > 0 ? '+' : ''}${rounded}%`
}
</script>

<template>
  <div class="slider">
    <label :for="id">{{ label }}</label>
    <output :for="id" class="muted">{{ display() }}</output>
    <input
      :id="id"
      type="range"
      :min="min"
      :max="max"
      step="1"
      :value="value"
      :disabled="disabled"
      :aria-valuetext="display()"
      title="Double-click to reset"
      @input="emit('change', Number(($event.target as HTMLInputElement).value))"
      @dblclick="emit('change', reset)"
    />
  </div>
</template>

<style scoped>
.slider {
  display: grid;
  grid-template-columns: 1fr auto;
}

.slider output {
  font-variant-numeric: tabular-nums;
}

.slider input {
  grid-column: 1 / -1;
  width: 100%;
  height: var(--target);
  margin: 0;
  accent-color: var(--fill);
}
</style>

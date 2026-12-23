<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import type { ClipSettings } from '~/engine/contract'
import SwitchField from '~/components/common/SwitchField.vue'

defineProps<{ settings: ClipSettings; disabled: boolean }>()

const emit = defineEmits<{ patch: [patch: Partial<ClipSettings>] }>()

function onFieldOrder(event: Event): void {
  const value = (event.target as HTMLSelectElement).value
  if (value === 'auto' || value === 'top' || value === 'bottom') emit('patch', { fieldOrder: value })
}
</script>

<template>
  <div class="form">
    <div class="field">
      <label class="field__label" for="field-order">Field order</label>
      <select id="field-order" class="control" :value="settings.fieldOrder" :disabled="disabled" @change="onFieldOrder">
        <option value="auto">Auto</option>
        <option value="top">Top first</option>
        <option value="bottom">Bottom first</option>
      </select>
    </div>
    <SwitchField
      :model-value="settings.autoColour"
      label="Auto Colour"
      description="Corrects colour once per shot, and never makes the clip worse."
      @update:model-value="(value: boolean) => emit('patch', { autoColour: value })"
    />
    <SwitchField
      :model-value="settings.remaster"
      label="Remaster"
      description="Calms colour speckle, and recovers detail when exporting."
      @update:model-value="(value: boolean) => emit('patch', { remaster: value })"
    />
    <SwitchField
      :model-value="settings.stabilise"
      label="Stabilise"
      description="Corrects shift and tilt inside a fixed crop."
      @update:model-value="(value: boolean) => emit('patch', { stabilise: value })"
    />
  </div>
</template>

<style scoped>
.form {
  display: grid;
  gap: 0.75rem;
}

.field {
  display: grid;
  gap: 0.35rem;
}

.field__label {
  font-size: 0.875rem;
  font-weight: 600;
  color: var(--text-muted);
}

.control {
  min-height: var(--target);
  padding: 0.45rem 0.6rem;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--surface);
  color: var(--text);
  font: inherit;
}
</style>

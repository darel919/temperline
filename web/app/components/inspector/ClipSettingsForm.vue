<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import type { ClipFacts, ClipSettings, FieldOrderSetting } from '~/engine/contract'
import AccordionSection from '~/components/common/AccordionSection.vue'
import InfoTip from '~/components/common/InfoTip.vue'
import SegmentedControl from '~/components/common/SegmentedControl.vue'
import SwitchField from '~/components/common/SwitchField.vue'
import AdjustSlider from '~/components/inspector/AdjustSlider.vue'

defineProps<{
  settings: ClipSettings
  changes: string[]
  detected: ClipFacts['fieldOrder']
  disabled: boolean
}>()

const emit = defineEmits<{ patch: [patch: Partial<ClipSettings>] }>()

const FIELD_ORDERS: { value: FieldOrderSetting; label: string }[] = [
  { value: 'auto', label: 'Auto' },
  { value: 'top', label: 'Top first' },
  { value: 'bottom', label: 'Bottom first' },
]

const FIELD_ORDER_VALUES: Record<FieldOrderSetting, string> = { auto: 'Auto', top: 'Top first', bottom: 'Bottom first' }
const DETECTED = { top: 'Auto found top field first.', bottom: 'Auto found bottom field first.', progressive: 'Auto found progressive video.' }
const MANUAL = [
  { key: 'brightness', label: 'Brightness' },
  { key: 'contrast', label: 'Contrast' },
  { key: 'warmth', label: 'Warmth' },
  { key: 'colour', label: 'Colour' },
] as const
</script>

<template>
  <fieldset class="form" :disabled="disabled">
    <legend class="sr-only">Picture settings</legend>
    <AccordionSection title="Auto Colour">
      <template #aside>
        <InfoTip about="Auto Colour" text="Corrects colour once per shot, and never makes the clip worse." />
        <SwitchField
          :model-value="settings.autoColour"
          label="Auto Colour"
          @update:model-value="(value: boolean) => emit('patch', { autoColour: value })"
        >
          <template #label><span class="sr-only">Auto Colour</span></template>
        </SwitchField>
      </template>
      <ul v-if="settings.autoColour && changes.length" class="chips" aria-label="Colour changes">
        <li v-for="change in changes" :key="change">{{ change }}</li>
      </ul>
      <AdjustSlider
        label="Amount"
        :value="settings.amount * 100"
        :min="0"
        :max="150"
        :reset="100"
        :disabled="!settings.autoColour"
        @change="(value) => emit('patch', { amount: value / 100 })"
      />
      <AdjustSlider
        v-for="slider in MANUAL"
        :key="slider.key"
        :label="slider.label"
        :value="settings[slider.key]"
        :min="-100"
        :max="100"
        :reset="0"
        signed
        @change="(value) => emit('patch', { [slider.key]: value })"
      />
    </AccordionSection>
    <div class="form__row">
      <SwitchField
        :model-value="settings.remaster"
        label="Remaster"
        description="Calms colour speckle, and recovers detail when exporting."
        @update:model-value="(value: boolean) => emit('patch', { remaster: value })"
      />
    </div>
    <div class="form__row">
      <SwitchField
        :model-value="settings.stabilise"
        label="Stabilise"
        description="Corrects shift and tilt inside a fixed crop."
        @update:model-value="(value: boolean) => emit('patch', { stabilise: value })"
      />
    </div>
    <AccordionSection title="Field order" :value="FIELD_ORDER_VALUES[settings.fieldOrder]">
      <SegmentedControl
        :model-value="settings.fieldOrder"
        legend="Field order"
        hide-legend
        :options="FIELD_ORDERS"
        @update:model-value="(value) => emit('patch', { fieldOrder: value })"
      />
      <p class="muted form__hint">{{ DETECTED[detected] }}</p>
    </AccordionSection>
  </fieldset>
</template>

<style scoped>
.form {
  display: grid;
  min-width: 0;
  margin: 0;
  padding: 0;
  border: 0;
  border-top: 1px solid var(--border);
}

.form__row {
  border-bottom: 1px solid var(--border);
}

.form__hint {
  font-size: 0.8125rem;
}

.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 0.3rem;
  margin: 0;
  padding: 0;
  list-style: none;
  font-size: 0.75rem;
}

.chips li {
  padding: 0.15rem 0.55rem;
  border-radius: 999px;
  background: var(--surface-raised);
}
</style>

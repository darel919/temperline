<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { ref, useId } from 'vue'
import AppIcon from '~/components/common/AppIcon.vue'

defineProps<{ title: string; value?: string }>()

const open = ref(false)
const id = useId()
</script>

<template>
  <div class="accordion">
    <div class="accordion__bar">
      <button type="button" class="accordion__toggle" :aria-expanded="open" :aria-controls="id" @click="open = !open">
        <AppIcon :name="open ? 'up' : 'down'" />
        <span>{{ title }}</span>
        <span v-if="value" class="muted accordion__value">{{ value }}</span>
      </button>
      <slot name="aside" />
    </div>
    <div v-show="open" :id="id" class="accordion__body">
      <slot />
    </div>
  </div>
</template>

<style scoped>
.accordion {
  border-bottom: 1px solid var(--border);
}

.accordion__bar {
  display: flex;
  align-items: center;
  gap: 0.25rem;
}

.accordion__toggle {
  display: flex;
  flex: 1;
  align-items: center;
  gap: 0.4rem;
  min-width: 0;
  min-height: var(--target);
  padding: 0;
  border: 0;
  background: none;
  color: inherit;
  font: inherit;
  font-weight: 650;
  text-align: left;
  cursor: pointer;
}

.accordion__value {
  margin-left: auto;
  font-weight: 400;
}

.accordion__body {
  display: grid;
  gap: 0.6rem;
  padding: 0.25rem 0 0.9rem;
}
</style>

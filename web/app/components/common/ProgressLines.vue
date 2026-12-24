<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
defineProps<{ percent: number; label: string; paused?: boolean }>()
</script>

<template>
  <div
    class="lines"
    :class="{ 'lines--paused': paused }"
    role="progressbar"
    :aria-label="label"
    aria-valuemin="0"
    aria-valuemax="100"
    :aria-valuenow="percent"
  >
    <span class="lines__done" :style="{ clipPath: `inset(0 ${100 - percent}% 0 0)` }" />
  </div>
</template>

<style scoped>
.lines {
  position: relative;
  height: 0.5rem;
  overflow: hidden;
  border-radius: 999px;
  background: repeating-linear-gradient(90deg, var(--control-border) 0 3px, transparent 3px 7px);
}

.lines__done {
  position: absolute;
  inset: 0;
  background: var(--temper);
  transition: clip-path 0.3s ease;
}

.lines--paused .lines__done {
  filter: saturate(0.25);
}
</style>

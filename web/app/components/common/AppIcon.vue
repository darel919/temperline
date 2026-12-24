<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
const PATHS = {
  play: 'M8 5.5v13l11-6.5z',
  pause: 'M7 5h3.5v14H7zM13.5 5H17v14h-3.5z',
  stop: 'M6.5 6.5h11v11h-11z',
  plus: 'M11 5h2v6h6v2h-6v6h-2v-6H5v-2h6z',
  up: 'm12 7.5 7 7-1.6 1.6-5.4-5.4-5.4 5.4L5 14.500z',
  down: 'm12 16.5-7-7 1.600-1.600 5.400 5.400 5.400-5.400L19 9.500z',
  close: 'm6.4 5 5.600 5.600L17.600 5 19 6.400 13.400 12l5.600 5.600-1.400 1.400-5.600-5.600L6.400 19 5 17.600l5.600-5.600L5 6.400z',
  grip: 'M8 5h2.500v2.500H8zM13.500 5H16v2.500h-2.500zM8 10.750h2.500v2.500H8zM13.500 10.750H16v2.500h-2.500zM8 16.500h2.500V19H8zM13.500 16.500H16V19h-2.500z',
  check: 'm9.5 17.6-5-5 1.6-1.6 3.400 3.400 8.400-8.400 1.6 1.600z',
  alert: 'M11 5h2v9h-2zM11 16.500h2v2.500h-2z',
  help: 'M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18zm0 2a7 7 0 1 0 0 14 7 7 0 0 0 0-14zm-1 10h2v2h-2zm1-8a3 3 0 0 1 1.200 5.750c-.200.100-.200.200-.200.450V14h-2v-.800c0-1 .500-1.850 1.400-2.250A1 1 0 1 0 11 10H9a3 3 0 0 1 3-3z',
  bell: 'M12 3a6 6 0 0 1 6 6v4l2 3v1H4v-1l2-3V9a6 6 0 0 1 6-6zm-2 15h4a2 2 0 0 1-4 0z',
  info: 'M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18zm0 2a7 7 0 1 0 0 14 7 7 0 0 0 0-14zm-1 5.500h2V17h-2zM11 7h2v2h-2z',
  chip: 'M9 3h2v3h2V3h2v3h3v3h3v2h-3v2h3v2h-3v3h-3v3h-2v-3h-2v3H9v-3H6v-3H3v-2h3v-2H3V9h3V6h3zm-1 5v8h8V8z',
  sliders: 'M4 6h9v2H4zm13-2h2v2h1v2h-1v2h-2zM4 16h3v2H4zm7-2h2v2h7v2h-7v2h-2z',
} as const

defineProps<{ name: keyof typeof PATHS }>()
</script>

<template>
  <svg class="icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false">
    <path :d="PATHS[name]" />
  </svg>
</template>

<style scoped>
.icon {
  flex: none;
  width: 1.25rem;
  height: 1.25rem;
  fill: currentColor;
}
</style>

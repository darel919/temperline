<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { ref } from 'vue'
import AppDialog from '~/components/common/AppDialog.vue'
import { useWorkspaceContext } from '~/workspace/context'

const workspace = useWorkspaceContext()
const remember = ref(false)

function proceed(): void {
  workspace.cpuGate.proceed(remember.value)
}

function cancel(): void {
  workspace.cpuGate.cancel()
}
</script>

<template>
  <AppDialog :open="workspace.cpuGate.open.value" title="CPU-only mode" fullscreen @close="cancel">
    <div class="cpu-only">
      <section class="cpu-only__body">
        <h3>Your device can't use its graphics processor for Temperline.</h3>
        <p>
          Conversion runs on the processor only. It will be much slower than on a device with WebGPU, and the time estimate
          may be far off. The output is the same quality. Battery and heat will be higher.
        </p>
        <p class="muted disclaimer">
          Temperline is provided as is, with no warranty. Keep your original files until you have checked each converted
          file. The developer is not responsible for slow conversions, overheating or data loss on devices without hardware
          graphics acceleration.
        </p>
      </section>
      <label class="cpu-only__remember">
        <input v-model="remember" type="checkbox" />
        <span>I understand. Don't show this again on this device.</span>
      </label>
      <div class="actions">
        <button type="button" class="btn" @click="cancel">Go back</button>
        <button type="button" class="btn btn--primary" data-autofocus @click="proceed">Convert on the processor</button>
      </div>
    </div>
  </AppDialog>
</template>

<style scoped>
.cpu-only {
  display: flex;
  flex-direction: column;
  gap: 1.25rem;
  max-width: 40rem;
  margin: auto;
  padding: 2rem 1.25rem;
}

.cpu-only h3 {
  font-size: 1.25rem;
  font-weight: 700;
  margin-bottom: 0.75rem;
}

.cpu-only__body {
  display: grid;
  gap: 0.75rem;
  font-size: 1.05rem;
}

.disclaimer {
  font-size: 0.9rem;
}

.cpu-only__remember {
  display: flex;
  align-items: center;
  gap: 0.6rem;
  min-height: var(--target);
  font-weight: 550;
}

.cpu-only__remember input {
  width: 1.4rem;
  height: 1.4rem;
  margin: 0;
}

.actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 0.6rem;
}
</style>

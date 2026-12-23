<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { closeBlocking, useBlockingNotice } from '~/feedback/notices'
import AppDialog from '~/components/common/AppDialog.vue'

const notice = useBlockingNotice()
</script>

<template>
  <AppDialog :open="notice !== null" :title="notice?.title ?? ''" @close="closeBlocking">
    <div v-if="notice" class="notice">
      <p v-for="(line, index) in notice.body" :key="index">{{ line }}</p>
    </div>
    <div class="actions">
      <button type="button" class="btn btn--primary" data-autofocus @click="closeBlocking">OK</button>
    </div>
  </AppDialog>
</template>

<style scoped>
.notice {
  display: grid;
  gap: 0.6rem;
}

.actions {
  display: flex;
  justify-content: flex-end;
  gap: 0.6rem;
}
</style>

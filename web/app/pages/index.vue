<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import QueuePanel from '~/components/queue/QueuePanel.vue'
import PreviewPane from '~/components/preview/PreviewPane.vue'
import InspectorPanel from '~/components/inspector/InspectorPanel.vue'
import ConvertBar from '~/components/convert/ConvertBar.vue'
</script>

<template>
  <div class="page">
    <main id="main" class="workspace">
      <QueuePanel />
      <PreviewPane />
      <InspectorPanel />
    </main>
    <ConvertBar />
  </div>
</template>

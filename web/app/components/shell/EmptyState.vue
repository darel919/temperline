<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import AppIcon from '~/components/common/AppIcon.vue'
import BrandMark from '~/components/common/BrandMark.vue'
import UnfinishedJobs from '~/components/queue/UnfinishedJobs.vue'
import { useClipIntake } from '~/intake/useClipIntake'

const intake = useClipIntake()
</script>

<template>
  <div class="empty">
    <section class="empty__drop" aria-labelledby="empty-heading">
      <BrandMark class="empty__mark" />
      <h2 id="empty-heading">Interlaced in.<br />Smooth out.</h2>
      <p class="muted">Turn camcorder MPEG-2 clips into smooth progressive .mp4 files.</p>
      <button type="button" class="btn btn--primary empty__choose" @click="intake.choose">
        <AppIcon name="plus" /> Choose clips
      </button>
      <p class="muted empty__hint">or drop them anywhere on this page</p>
      <p class="muted empty__small">.mpg, .mpeg, .vob, .mod, .m2p. Your footage stays on this device.</p>
    </section>
    <UnfinishedJobs />
  </div>
</template>

<style scoped>
.empty {
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: center;
  gap: 1rem;
  min-height: 0;
  overflow: auto;
  padding: 1rem;
}

.empty__drop {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 0.9rem;
  width: min(48rem, 100%);
  margin-block: auto;
  padding: 3rem 1.25rem;
  border: 2px dashed var(--control-border);
  border-radius: calc(var(--radius-large) + 0.5rem);
  background: var(--surface);
  text-align: center;
}

.empty__mark {
  width: 8rem;
  height: 5rem;
}

.empty h2 {
  font-size: clamp(2rem, 6vw, 3.25rem);
  font-weight: 800;
  letter-spacing: -0.02em;
}

.empty__choose {
  min-height: 3.25rem;
  padding-inline: 1.75rem;
  font-size: 1.05rem;
}

.empty__small {
  font-size: 0.8125rem;
}

@media (pointer: coarse) {
  .empty__hint {
    display: none;
  }
}
</style>

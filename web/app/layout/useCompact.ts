// SPDX-License-Identifier: AGPL-3.0-only

import { onUnmounted, ref, type Ref } from 'vue'

export const COMPACT_QUERY = '(max-width: 899px)'

export function useCompact(): Ref<boolean> {
  const query = window.matchMedia(COMPACT_QUERY)
  const compact = ref(query.matches)
  const update = () => {
    compact.value = query.matches
  }
  query.addEventListener('change', update)
  onUnmounted(() => query.removeEventListener('change', update))
  return compact
}

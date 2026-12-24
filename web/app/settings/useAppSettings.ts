// SPDX-License-Identifier: AGPL-3.0-only

import { ref, watch, type Ref } from 'vue'
import { notify } from '~/feedback/notices'
import { writeStoredJson } from '~/storage/localStore'
import { loadAppSettings, SETTINGS_KEY, type AppSettings } from '~/settings/appSettings'

export function useAppSettings(): Ref<AppSettings> {
  const settings = ref<AppSettings>(loadAppSettings())
  watch(
    settings,
    (value) => {
      if (!writeStoredJson(SETTINGS_KEY, value)) notify("Settings couldn't be saved on this device.", 'warning')
    },
    { deep: true },
  )
  return settings
}

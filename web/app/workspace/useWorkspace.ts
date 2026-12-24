// SPDX-License-Identifier: AGPL-3.0-only

import { computed, ref } from 'vue'
import { useAppSettings } from '~/settings/useAppSettings'
import { useDeviceProfile } from '~/device/useDeviceProfile'
import { useOutputFolder } from '~/output/useOutputFolder'
import { useClipQueue } from '~/clips/useClipQueue'
import { useConversion } from '~/conversion/useConversion'
import { usePreview } from '~/preview/usePreview'
import { useJobKeepAlive } from '~/keepalive/useJobKeepAlive'
import { useBatteryGuard } from '~/keepalive/useBatteryGuard'
import { useCpuOnlyGate } from '~/workspace/useCpuOnlyGate'
import { useJobs } from '~/jobs/useJobs'
import { useBenchmark } from '~/device/useBenchmark'
import { useThermalWarning } from '~/keepalive/useThermalWarning'

export function useWorkspace() {
  const settings = useAppSettings()
  const device = useDeviceProfile()
  const folder = useOutputFolder()
  const jobs = useJobs()
  const queue = useClipQueue(jobs.claim)
  const benchmark = useBenchmark()
  const cpuGate = useCpuOnlyGate(device.report)
  const conversion = useConversion({
    queue,
    settings,
    device: device.report,
    folder,
    confirmCpuOnly: cpuGate.confirm,
    jobs,
    benchmarking: benchmark.running,
  })
  const hot = useThermalWarning(conversion.running)
  const preview = usePreview({
    clip: queue.selected,
    output: computed(() => settings.value.output),
    fullQuality: computed(() => settings.value.fullQualityPreview),
    busy: conversion.running,
    yielding: computed(() => conversion.running.value || benchmark.running.value),
    proxyEligible: computed(() => device.report.value !== null && device.report.value.filterPath !== 'cpu'),
  })
  useJobKeepAlive({
    running: conversion.running,
    keepAwake: computed(() => settings.value.output.keepAwake),
    onHiddenTooLong: conversion.pauseForTab,
    onVisibleAgain: conversion.resumeAfterTab,
  })
  useBatteryGuard({
    active: conversion.running,
    onLow: conversion.pauseForBattery,
    onCharging: conversion.resumeAfterBattery,
  })
  const deviceOpen = ref(false)
  const networkOpen = ref(false)
  const settingsOpen = ref(false)
  return {
    settings,
    device,
    folder,
    queue,
    jobs,
    benchmark,
    hot,
    cpuGate,
    conversion,
    preview,
    deviceOpen,
    networkOpen,
    settingsOpen,
  }
}

export type Workspace = ReturnType<typeof useWorkspace>

// SPDX-License-Identifier: AGPL-3.0-only

import type { ClipItem } from '~/clips/clipItem'
import type { DeviceReport, OutputSettings } from '~/engine/contract'
import { resolveCodec } from '~/device/codec'
import { deviceFingerprint } from '~/device/fingerprint'
import { isCpuOnlyAcknowledged } from '~/device/cpuAcknowledgement'
import type { OutputDestination } from '~/settings/appSettings'
import { readStorageFigures } from '~/storage/quota'
import { notify, showBlocking } from '~/feedback/notices'
import type { OutputFolder } from '~/output/useOutputFolder'

export interface PreflightInput {
  device: DeviceReport | null
  output: OutputSettings
  destination: OutputDestination
  folder: OutputFolder
  clips: ClipItem[]
  confirmCpuOnly: () => Promise<boolean>
}

const GIGABYTE = 1024 ** 3
const OUTPUT_AND_CHECKPOINTS = 2

function formatGigabytes(bytes: number): string {
  return `${(bytes / GIGABYTE).toFixed(1)} GB`
}

async function checkFolder(folder: OutputFolder): Promise<boolean> {
  if (!folder.handle.value) {
    showBlocking('Choose an output folder', ['Pick the folder where converted files should go, or choose Download in the bottom bar.'])
    return false
  }
  if (await folder.ensureWritable()) return true
  showBlocking("Temperline can't write to the folder", [`Allow writing to ${folder.name.value ?? 'the folder'} when the browser asks, then convert again.`])
  return false
}

function checkCodec(input: PreflightInput, device: DeviceReport): boolean {
  if (resolveCodec(input.output.format, device.encoders)) return true
  showBlocking("This browser can't encode video", [
    "This browser has no video encoder that Temperline can use. Use the Temperline Mac app on an Apple silicon Mac.",
  ])
  return false
}

async function checkStorage(clips: ClipItem[]): Promise<boolean> {
  const figures = await readStorageFigures()
  const needed = clips.reduce((total, clip) => total + clip.file.size * OUTPUT_AND_CHECKPOINTS, 0)
  if (!figures || figures.freeBytes >= needed) return true
  showBlocking('Not enough free space', [
    `These clips need about ${formatGigabytes(needed)} of free space for the output. This device has ${formatGigabytes(figures.freeBytes)} free.`,
    'Remove some clips or free space, then convert again.',
  ])
  return false
}

async function checkCpuOnly(input: PreflightInput, device: DeviceReport): Promise<boolean> {
  if (device.filterPath !== 'cpu') return true
  if (isCpuOnlyAcknowledged(deviceFingerprint(device))) return true
  return input.confirmCpuOnly()
}

export async function preflight(input: PreflightInput): Promise<boolean> {
  const device = input.device
  if (!device) {
    notify('Still checking this device. Try again in a moment.', 'info')
    return false
  }
  if (!checkCodec(input, device)) return false
  if (input.destination === 'folder' && !(await checkFolder(input.folder))) return false
  if (!(await checkCpuOnly(input, device))) return false
  return checkStorage(input.clips)
}

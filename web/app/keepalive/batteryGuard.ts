// SPDX-License-Identifier: AGPL-3.0-only

export const LOW_BATTERY_LEVEL = 0.2

interface BatteryManagerLike extends EventTarget {
  level: number
  charging: boolean
}

type NavigatorWithBattery = Navigator & { getBattery?: () => Promise<BatteryManagerLike> }

export interface BatteryHandlers {
  onLow: () => void
  onCharging: () => void
}

export async function watchBattery(handlers: BatteryHandlers): Promise<() => void> {
  const getBattery = (navigator as NavigatorWithBattery).getBattery
  if (!getBattery) return () => undefined
  const battery = await getBattery.call(navigator)
  const check = () => {
    if (battery.charging) handlers.onCharging()
    else if (battery.level < LOW_BATTERY_LEVEL) handlers.onLow()
  }
  battery.addEventListener('levelchange', check)
  battery.addEventListener('chargingchange', check)
  check()
  return () => {
    battery.removeEventListener('levelchange', check)
    battery.removeEventListener('chargingchange', check)
  }
}

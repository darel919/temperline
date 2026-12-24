// SPDX-License-Identifier: AGPL-3.0-only

export type PressureState = 'nominal' | 'fair' | 'serious' | 'critical'

interface PressureRecordLike {
  state: PressureState
}

interface PressureObserverLike {
  observe(source: 'cpu'): Promise<void>
  disconnect(): void
}

type PressureObserverConstructor = new (callback: (records: PressureRecordLike[]) => void) => PressureObserverLike

export function isHot(state: PressureState): boolean {
  return state === 'serious' || state === 'critical'
}

export async function watchPressure(onState: (state: PressureState) => void): Promise<() => void> {
  const Observer = (globalThis as { PressureObserver?: PressureObserverConstructor }).PressureObserver
  if (!Observer) return () => undefined
  const observer = new Observer((records) => {
    const latest = records.at(-1)
    if (latest) onState(latest.state)
  })
  await observer.observe('cpu')
  return () => observer.disconnect()
}

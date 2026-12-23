// SPDX-License-Identifier: AGPL-3.0-only

export type Release = () => void

export type TryHold = (name: string) => Promise<Release | null>

export const outputLock = (name: string) => `temperline.output.${name}`

export const jobLock = (id: string) => `temperline.job.${id}`

export const tryHold: TryHold = (name) =>
  new Promise((resolve, reject) => {
    navigator.locks
      .request(name, { ifAvailable: true }, (lock) => {
        if (!lock) {
          resolve(null)
          return undefined
        }
        return new Promise<void>((release) => resolve(release))
      })
      .catch(reject)
  })

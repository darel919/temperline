// SPDX-License-Identifier: AGPL-3.0-only

import { expect, test } from 'bun:test'
import { spawnSync } from 'node:child_process'
import { join } from 'node:path'

const web = join(import.meta.dir, '..')

test('a static build on Vercel still writes the folder vercel.json serves', () => {
  const script = `
    globalThis.defineNuxtConfig = (config) => config
    const { default: config } = await import('./nuxt.config.ts')
    const { createNitro } = await import('nitropack')
    const nitro = await createNitro({ static: true, preset: config.nitro.preset })
    console.log(nitro.options.output.publicDir)
    await nitro.close()
  `
  const result = spawnSync(process.execPath, ['-e', script], {
    cwd: web,
    env: { ...process.env, VERCEL: '1' },
    encoding: 'utf8',
  })
  expect(result.status).toBe(0)
  expect(result.stdout.trim()).toMatch(/\/\.output\/public$/)
})

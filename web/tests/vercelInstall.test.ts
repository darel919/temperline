// SPDX-License-Identifier: AGPL-3.0-only

import { expect, test } from 'bun:test'
import { spawnSync } from 'node:child_process'
import { mkdtemp, mkdir, readFile, rm, writeFile, copyFile, chmod } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const repo = join(import.meta.dir, '..', '..')

test('the Vercel install puts wasm-bindgen where the engine build looks for it', async () => {
  const root = await mkdtemp(join(tmpdir(), 'vercel-install-'))
  try {
    const web = join(root, 'web')
    const engine = join(root, 'engine')
    const bin = join(root, 'bin')
    const home = join(root, 'home')
    await Promise.all([
      mkdir(join(web, 'scripts'), { recursive: true }),
      mkdir(engine, { recursive: true }),
      mkdir(bin),
      mkdir(home),
    ])
    await copyFile(join(repo, 'web', 'scripts', 'vercel-install.sh'), join(web, 'scripts', 'vercel-install.sh'))
    await copyFile(join(repo, 'engine', 'Cargo.lock'), join(engine, 'Cargo.lock'))

    const lock = await readFile(join(engine, 'Cargo.lock'), 'utf8')
    const version = /name = "wasm-bindgen"\nversion = "([^"]+)"/.exec(lock)?.[1]
    expect(version).toBeDefined()
    const release = `wasm-bindgen-${version}-x86_64-unknown-linux-musl`
    const binary = 'fake wasm-bindgen'
    await mkdir(join(root, 'release', release), { recursive: true })
    await writeFile(join(root, 'release', release, 'wasm-bindgen'), binary)
    spawnSync('tar', ['-czf', join(root, 'archive.tar.gz'), '-C', join(root, 'release'), release], { stdio: 'ignore' })

    const stub = (name: string, body: string) => writeFile(join(bin, name), `#!/bin/sh\n${body}\n`).then(() => chmod(join(bin, name), 0o755))
    await stub('rustup', 'exit 0')
    await stub('bun', 'exit 0')
    await stub('curl', `cat '${join(root, 'archive.tar.gz')}'`)

    const result = spawnSync('sh', [join(web, 'scripts', 'vercel-install.sh')], {
      cwd: web,
      env: { HOME: home, PATH: `${bin}:${process.env.PATH ?? ''}` },
      encoding: 'utf8',
    })

    expect(result.stderr).toBe('')
    expect(result.status).toBe(0)
    expect(await readFile(join(engine, 'target', 'tools', 'bin', 'wasm-bindgen'), 'utf8')).toBe(binary)
  } finally {
    await rm(root, { recursive: true, force: true })
  }
})

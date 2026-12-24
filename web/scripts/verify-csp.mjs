// SPDX-License-Identifier: AGPL-3.0-only

import { createHash } from 'node:crypto'
import { readFileSync, readdirSync, statSync } from 'node:fs'
import { join } from 'node:path'

const OUTPUT = '.output/public'
const INLINE_SCRIPT = /<script((?:\s[^>]*)?)>([\s\S]*?)<\/script>/g
const INERT_TYPES = new Set(['application/json', 'importmap'])

function htmlFiles(directory) {
  return readdirSync(directory).flatMap((name) => {
    const path = join(directory, name)
    if (statSync(path).isDirectory()) return htmlFiles(path)
    return name.endsWith('.html') ? [path] : []
  })
}

function hashOf(text) {
  return `sha256-${createHash('sha256').update(text, 'utf8').digest('base64')}`
}

function allowedHashes() {
  const config = JSON.parse(readFileSync('vercel.json', 'utf8'))
  const headers = config.headers.flatMap((rule) => rule.headers)
  const policy = headers.find((header) => header.key === 'Content-Security-Policy')?.value ?? ''
  const scriptSource = policy.split(';').map((directive) => directive.trim()).find((directive) => directive.startsWith('script-src '))
  return new Set((scriptSource ?? '').split(/\s+/).filter((token) => token.startsWith("'sha256-")).map((token) => token.slice(1, -1)))
}

function inlineScriptHashes(html) {
  const hashes = []
  for (const [, attributes, body] of html.matchAll(INLINE_SCRIPT)) {
    const type = /type="([^"]+)"/.exec(attributes)?.[1] ?? 'text/javascript'
    if (INERT_TYPES.has(type) || /\ssrc=/.test(attributes)) continue
    hashes.push(hashOf(body))
  }
  return hashes
}

const allowed = allowedHashes()
const problems = []
const seen = new Set()
for (const file of htmlFiles(OUTPUT)) {
  const html = readFileSync(file, 'utf8')
  if (/<style[\s>]/.test(html) || /\sstyle="/.test(html)) problems.push(`${file}: inline style is blocked by the CSP`)
  for (const hash of inlineScriptHashes(html)) {
    seen.add(hash)
    if (!allowed.has(hash)) problems.push(`${file}: inline script ${hash} is not in script-src in vercel.json`)
  }
}
for (const hash of allowed) {
  if (!seen.has(hash)) problems.push(`vercel.json allows ${hash} but no page uses it`)
}

if (problems.length > 0) {
  console.error(problems.join('\n'))
  process.exit(1)
}
console.log(`CSP check passed: ${seen.size} inline script hash(es) allowed in vercel.json.`)

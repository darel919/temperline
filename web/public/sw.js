// SPDX-License-Identifier: AGPL-3.0-only

const SHARE_INBOX = 'temperline-share-inbox'
const SHARE_PATH = '/share'

self.addEventListener('install', () => self.skipWaiting())

self.addEventListener('activate', (event) => event.waitUntil(self.clients.claim()))

self.addEventListener('fetch', (event) => {
  const url = new URL(event.request.url)
  if (event.request.method !== 'POST' || url.pathname !== SHARE_PATH) return
  event.respondWith(receiveShare(event.request))
})

async function receiveShare(request) {
  const form = await request.formData()
  const inbox = await caches.open(SHARE_INBOX)
  for (const file of form.getAll('files')) {
    if (!(file instanceof File)) continue
    const key = `/share-inbox/${crypto.randomUUID()}/${encodeURIComponent(file.name)}`
    await inbox.put(key, new Response(file, { headers: { 'Content-Type': file.type || 'application/octet-stream' } }))
  }
  return Response.redirect('/', 303)
}

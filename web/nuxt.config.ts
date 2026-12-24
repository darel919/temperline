// SPDX-License-Identifier: AGPL-3.0-only

export default defineNuxtConfig({
  compatibilityDate: '2026-12-23',
  ssr: false,
  buildId: 'temperline-web',
  telemetry: false,
  experimental: { entryImportMap: false },
  devtools: { enabled: false },
  components: [{ path: '~/components', pathPrefix: false }],
  css: ['~/assets/css/base.css', '~/assets/css/main.css'],
  app: {
    head: {
      htmlAttrs: { lang: 'en' },
      title: 'Temperline Web',
      meta: [
        { name: 'viewport', content: 'width=device-width, initial-scale=1, viewport-fit=cover' },
        { name: 'description', content: 'Converts interlaced MPEG-2 camcorder footage to smooth progressive video. Your footage stays on this device.' },
        { name: 'theme-color', content: '#fbfaf8', media: '(prefers-color-scheme: light)' },
        { name: 'theme-color', content: '#151719', media: '(prefers-color-scheme: dark)' },
      ],
      link: [
        { rel: 'manifest', href: '/manifest.webmanifest' },
        { rel: 'icon', type: 'image/png', sizes: '192x192', href: '/icons/icon-192.png' },
        { rel: 'apple-touch-icon', href: '/icons/icon-192.png' },
      ],
    },
  },
  routeRules: {
    '/**': {
      headers: { 'Cross-Origin-Opener-Policy': 'same-origin', 'Cross-Origin-Embedder-Policy': 'require-corp' },
    },
  },
  vite: {
    worker: { format: 'es' },
    server: {
      headers: { 'Cross-Origin-Opener-Policy': 'same-origin', 'Cross-Origin-Embedder-Policy': 'require-corp' },
    },
  },
  nitro: {
    preset: 'static',
    prerender: { routes: ['/', '/help'] },
  },
  typescript: { strict: true },
})

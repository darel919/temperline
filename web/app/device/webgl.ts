// SPDX-License-Identifier: AGPL-3.0-only

export interface WebGl2Probe {
  available: boolean
  rendererName: string | null
}

export function probeWebGl2(): WebGl2Probe {
  const canvas = document.createElement('canvas')
  const context = canvas.getContext('webgl2')
  if (!context) return { available: false, rendererName: null }
  const floatBuffers = context.getExtension('EXT_color_buffer_float') !== null
  const debugInfo = context.getExtension('WEBGL_debug_renderer_info')
  const renderer: unknown = debugInfo ? context.getParameter(debugInfo.UNMASKED_RENDERER_WEBGL) : null
  context.getExtension('WEBGL_lose_context')?.loseContext()
  return {
    available: floatBuffers,
    rendererName: typeof renderer === 'string' ? renderer : null,
  }
}

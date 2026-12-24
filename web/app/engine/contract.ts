// SPDX-License-Identifier: AGPL-3.0-only

export type FilterPath = 'webgpu' | 'webgl2' | 'cpu'

export type FieldOrderSetting = 'auto' | 'top' | 'bottom'

export type ShapeSetting = 'auto' | '4:3' | '16:9'

export interface OutputSettings {
  format: 'hevc' | 'h264'
  size: '720p' | 'original'
  detail: 'off' | 'light'
  keepAwake: boolean
}

export interface ClipSettings {
  fieldOrder: FieldOrderSetting
  shape: ShapeSetting
  autoColour: boolean
  amount: number
  brightness: number
  contrast: number
  warmth: number
  colour: number
  remaster: boolean
  stabilise: boolean
  trim: { start: number; end: number } | null
}

export interface ClipFacts {
  width: number
  height: number
  frameRate: [number, number]
  durationSeconds: number
  fieldOrder: 'top' | 'bottom' | 'progressive'
  shape: '4:3' | '16:9'
  audio: { codec: 'ac3' | 'mp2' | 'lpcm'; channels: number; sampleRate: number } | null
  colourChanges: string[]
}

export interface DeviceReport {
  userAgent: string
  cores: number
  memoryGigabytes: number | null
  crossOriginIsolated: boolean
  gpuName: string | null
  webgpu: boolean
  webgl2: boolean
  wakeLock: boolean
  folderOutput: boolean
  encoders: { codec: 'hevc10' | 'hevc8' | 'h264'; hardware: boolean; software: boolean }[]
  filterPath: FilterPath
}

export interface Progress {
  framesDone: number
  framesTotal: number
  secondsRemaining: number | null
}

export interface ConversionReport {
  outputName: string
  codec: 'hevc10' | 'hevc8' | 'h264'
  hardwareEncoder: boolean | null
  filterPath: FilterPath
  frames: number
  wallSeconds: number
  stageSeconds: { decode: number; filter: number; encode: number; mux: number } | null
  repairedDamage: boolean
}

export interface ProxyChunk {
  data: Uint8Array
  seconds: number
  keyframe: boolean
}

export type JobCommand = 'pause' | 'resume' | 'cancel'

export type WorkerRequest =
  | { type: 'probe'; id: string; file: File }
  | { type: 'preview'; id: string; file: File; clip: ClipSettings; output: OutputSettings; atSeconds: number; fullQuality: boolean }
  | {
      type: 'convert'
      id: string
      file: File
      clip: ClipSettings
      output: OutputSettings
      sampleSeconds: number | null
      outputName: string
      recordedAt: number | null
      jobId: string | null
    }
  | { type: 'proxy'; id: string; file: File; clip: ClipSettings; output: OutputSettings }
  | { type: 'stopProxy'; id: string }
  | { type: 'release'; id: string; file: File }
  | { type: JobCommand; id: string }

export type EngineMessage =
  | Extract<WorkerRequest, { type: 'probe' | 'preview' | 'proxy' | 'stopProxy' | 'release' }>
  | (Extract<WorkerRequest, { type: 'convert' }> & { signal: SharedArrayBuffer })

export type WorkerEvent =
  | { type: 'probed'; id: string; facts: ClipFacts }
  | { type: 'previewed'; id: string; before: ImageBitmap; after: ImageBitmap; reduced: boolean }
  | { type: 'progress'; id: string; progress: Progress }
  | { type: 'proxyChunks'; id: string; width: number; height: number; chunks: ProxyChunk[] }
  | { type: 'proxyEnded'; id: string; complete: boolean }
  | { type: 'done'; id: string; file: string; report: ConversionReport }
  | { type: 'cancelled'; id: string }
  | { type: 'failed'; id: string; message: string }

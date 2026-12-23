// SPDX-License-Identifier: AGPL-3.0-only

export interface PlanarPicture {
  width: number
  height: number
  luma: Uint8Array
  chroma: Uint8Array
  inputTenBit: boolean
  pal: boolean
}

export function colourSpace(pal: boolean): VideoColorSpaceInit {
  return { primaries: pal ? 'bt470bg' : 'smpte170m', transfer: 'bt709', matrix: 'smpte170m', fullRange: false }
}

const words = (bytes: Uint8Array) => new Uint16Array(bytes.buffer, bytes.byteOffset, bytes.byteLength / 2)

function narrow(source: Uint16Array, target: Uint8Array, offset: number): void {
  for (let index = 0; index < source.length; index += 1) {
    target[offset + index] = Math.min(255, ((source[index]! >> 6) + 2) >> 2)
  }
}

function planar10(picture: PlanarPicture): Uint16Array {
  const luma = words(picture.luma)
  const chroma = words(picture.chroma)
  const quarter = chroma.length / 2
  const data = new Uint16Array(luma.length + chroma.length)
  for (let index = 0; index < luma.length; index += 1) data[index] = luma[index]! >> 6
  for (let index = 0; index < quarter; index += 1) {
    data[luma.length + index] = chroma[index * 2]! >> 6
    data[luma.length + quarter + index] = chroma[index * 2 + 1]! >> 6
  }
  return data
}

function semiPlanar8(picture: PlanarPicture): Uint8Array {
  const samples = picture.width * picture.height
  const data = new Uint8Array((samples * 3) / 2)
  if (picture.inputTenBit) {
    narrow(words(picture.luma), data, 0)
    narrow(words(picture.chroma), data, samples)
  } else {
    data.set(picture.luma, 0)
    data.set(picture.chroma, samples)
  }
  return data
}

export function videoFrame(picture: PlanarPicture, tenBit: boolean, timestamp: number): VideoFrame {
  return new VideoFrame(tenBit ? planar10(picture) : semiPlanar8(picture), {
    format: (tenBit ? 'I420P10' : 'NV12') as VideoPixelFormat,
    codedWidth: picture.width,
    codedHeight: picture.height,
    timestamp,
    colorSpace: colourSpace(picture.pal),
  })
}

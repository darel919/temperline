// SPDX-License-Identifier: AGPL-3.0-only

import Metal

struct PlaneSet {
    var luma: any MTLTexture
    var cb: any MTLTexture
    var cr: any MTLTexture

    var all: [any MTLTexture] { [luma, cb, cr] }

    init(context: MetalContext, width: Int, height: Int, format: MTLPixelFormat, shared: Bool = false) throws {
        luma = try context.texture(format, width: width, height: height, shared: shared)
        cb = try context.texture(format, width: width / 2, height: height / 2, shared: shared)
        cr = try context.texture(format, width: width / 2, height: height / 2, shared: shared)
    }
}

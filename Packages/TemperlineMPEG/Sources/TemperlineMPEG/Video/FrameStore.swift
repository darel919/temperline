// SPDX-License-Identifier: AGPL-3.0-only

struct PlaneView {
    var base: UnsafeMutablePointer<UInt8>
    var stride: Int
    var width: Int
    var height: Int

    func field(_ parity: Int) -> PlaneView {
        PlaneView(base: base + parity * stride, stride: stride * 2, width: width, height: height / 2)
    }
}

final class PictureBuffer {
    let width: Int
    let height: Int
    private let storage: UnsafeMutablePointer<UInt8>
    private let byteCount: Int
    var topFieldFirst = false
    var repeatFirstField = false
    var isProgressive = false
    var isDamaged = false
    var pts: Int64?

    init(width: Int, height: Int) {
        self.width = width
        self.height = height
        byteCount = width * height * 3 / 2
        storage = .allocate(capacity: byteCount)
        storage.initialize(repeating: 128, count: byteCount)
    }

    deinit {
        storage.deallocate()
    }

    var luma: PlaneView { PlaneView(base: storage, stride: width, width: width, height: height) }

    var cb: PlaneView { chroma(offset: width * height) }

    var cr: PlaneView { chroma(offset: width * height * 5 / 4) }

    private func chroma(offset: Int) -> PlaneView {
        PlaneView(base: storage + offset, stride: width / 2, width: width / 2, height: height / 2)
    }

    func cropped(_ plane: PlaneView, width: Int, height: Int) -> Plane {
        var samples = [UInt8](repeating: 0, count: width * height)
        samples.withUnsafeMutableBufferPointer { destination in
            guard let base = destination.baseAddress else { return }
            for row in 0..<height {
                (base + row * width).update(from: plane.base + row * plane.stride, count: width)
            }
        }
        return Plane(width: width, height: height, samples: samples)
    }
}

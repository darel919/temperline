// SPDX-License-Identifier: AGPL-3.0-only

struct PictureContext: @unchecked Sendable {
    let header: PictureHeader
    let matrices: QuantiserMatrices
    let destination: PictureBuffer
    let forward: PictureBuffer?
    let backward: PictureBuffer?
    let isSecondField: Bool
    let macroblockWidth: Int
    let macroblockHeight: Int
    let decoded: UnsafeMutablePointer<Bool>

    var isField: Bool { header.structure != .frame }

    var parity: Int { header.structure == .bottomField ? 1 : 0 }

    var rows: Int { isField ? macroblockHeight / 2 : macroblockHeight }

    func referenceBuffer(direction: Int, fieldParity: Int) -> PictureBuffer? {
        if direction == 1 { return backward }
        if header.codingType == .predicted && isSecondField && fieldParity != parity { return destination }
        return forward
    }
}

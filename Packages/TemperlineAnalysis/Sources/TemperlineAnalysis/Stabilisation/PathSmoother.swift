// SPDX-License-Identifier: AGPL-3.0-only

struct PathSmoother {
    private static let iterations = 200

    private let stiffness: Double
    private let penalty: Double
    private var pivot: [Double]
    private var near: [Double]
    private var far: [Double]

    init(count: Int, radius: Double) {
        stiffness = radius * radius * radius * radius
        penalty = max(radius * radius, 4)
        var diagonal = [Double](repeating: 1 + penalty, count: count)
        var first = [Double](repeating: 0, count: count)
        var second = [Double](repeating: 0, count: count)
        for index in 0..<max(count - 2, 0) {
            diagonal[index] += stiffness
            diagonal[index + 1] += 4 * stiffness
            diagonal[index + 2] += stiffness
            first[index] -= 2 * stiffness
            first[index + 1] -= 2 * stiffness
            second[index] += stiffness
        }
        pivot = diagonal
        near = first
        far = second
        factorise()
    }

    func smooth(_ path: [Float], within limit: Float) -> [Float] {
        let target = path.map(Double.init)
        let reach = Double(limit)
        var held = target
        var excess = [Double](repeating: 0, count: target.count)
        for _ in 0..<Self.iterations {
            let free = solve(target.indices.map { target[$0] + penalty * (held[$0] - excess[$0]) })
            for index in target.indices {
                let wanted = free[index] + excess[index]
                held[index] = min(max(wanted, target[index] - reach), target[index] + reach)
                excess[index] = wanted - held[index]
            }
        }
        return held.map(Float.init)
    }

    private mutating func factorise() {
        for index in pivot.indices {
            if index > 0 { pivot[index] -= near[index - 1] * near[index - 1] * pivot[index - 1] }
            if index > 1 { pivot[index] -= far[index - 2] * far[index - 2] * pivot[index - 2] }
            if index < pivot.count - 1 {
                if index > 0 { near[index] -= far[index - 1] * pivot[index - 1] * near[index - 1] }
                near[index] /= pivot[index]
            }
            if index < pivot.count - 2 { far[index] /= pivot[index] }
        }
    }

    private func solve(_ values: [Double]) -> [Double] {
        var result = values
        let count = result.count
        for index in 0..<count {
            if index > 0 { result[index] -= near[index - 1] * result[index - 1] }
            if index > 1 { result[index] -= far[index - 2] * result[index - 2] }
        }
        for index in 0..<count { result[index] /= pivot[index] }
        for index in stride(from: count - 1, through: 0, by: -1) {
            if index < count - 1 { result[index] -= near[index] * result[index + 1] }
            if index < count - 2 { result[index] -= far[index] * result[index + 2] }
        }
        return result
    }
}

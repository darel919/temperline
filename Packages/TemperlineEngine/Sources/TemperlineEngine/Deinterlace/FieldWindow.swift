// SPDX-License-Identifier: AGPL-3.0-only

struct FieldWindow {
    static let reach = 3

    private(set) var fields: [FieldUnit] = []
    private var spare: [FieldUnit] = []
    private(set) var count = 0

    mutating func recycled() -> FieldUnit? {
        spare.popLast()
    }

    mutating func append(_ field: FieldUnit) {
        field.index = count
        fields.append(field)
        count += 1
    }

    func field(_ index: Int) -> FieldUnit? {
        guard let first = fields.first?.index, index >= first, index - first < fields.count else { return nil }
        return fields[index - first]
    }

    func neighbours(of index: Int) -> [(field: FieldUnit, distance: Int)] {
        guard let centre = field(index) else { return [] }
        return [-1, 1, -2, 2, -3, 3].compactMap { distance in
            guard let other = field(index + distance), other.shot == centre.shot else { return nil }
            return (other, distance)
        }
    }

    mutating func retire(before index: Int) {
        while let first = fields.first, first.index < index {
            spare.append(fields.removeFirst())
        }
    }
}

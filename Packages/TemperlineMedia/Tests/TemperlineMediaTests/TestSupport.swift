// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
@testable import TemperlineMedia

struct TempDirectory {
    let url: URL

    init() throws {
        url = FileManager.default.temporaryDirectory
            .appendingPathComponent("TemperlineTests-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
    }

    func cleanup() {
        try? FileManager.default.removeItem(at: url)
    }

    @discardableResult
    func write(_ relativePath: String, bytes: Int = 32, modified: Date? = nil) throws -> URL {
        let fileURL = url.appendingPathComponent(relativePath)
        try FileManager.default.createDirectory(
            at: fileURL.deletingLastPathComponent(),
            withIntermediateDirectories: true
        )
        let data = Data((0..<bytes).map { UInt8($0 % 251) })
        try data.write(to: fileURL)
        if let modified {
            try FileManager.default.setAttributes(
                [.modificationDate: modified],
                ofItemAtPath: fileURL.path
            )
        }
        return fileURL
    }
}

func makeCardVolume(in root: URL, name: String = "CARD") throws -> URL {
    let volume = root.appendingPathComponent(name, isDirectory: true)
    let folder = volume.appendingPathComponent("MP_ROOT/101PNV01", isDirectory: true)
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    try Data([0x00, 0x00, 0x01, 0xBA, 0x44, 0x00]).write(
        to: folder.appendingPathComponent("M2U00001.MPG")
    )
    return volume
}

func detectCard(at volume: URL, probe: @escaping @Sendable (URL) -> Bool = { _ in true }) throws -> Card {
    let detector = CardDetector(probe: probe)
    guard let card = detector.detect(at: volume) else {
        throw TestSupportError.expectedCard
    }
    return card
}

enum TestSupportError: Error {
    case expectedCard
}

func snapshotFiles(in root: URL) throws -> [String: String] {
    let keys: Set<URLResourceKey> = [.isRegularFileKey, .isSymbolicLinkKey]
    guard
        let enumerator = FileManager.default.enumerator(
            at: root,
            includingPropertiesForKeys: Array(keys),
            options: [.skipsHiddenFiles]
        )
    else { return [:] }
    var snapshot: [String: String] = [:]
    let rootPath = root.standardizedFileURL.path
    for case let url as URL in enumerator {
        guard
            let values = try? url.resourceValues(forKeys: keys),
            values.isRegularFile == true,
            values.isSymbolicLink != true
        else { continue }
        let path = url.standardizedFileURL.path
        let relative = String(path.dropFirst(rootPath.count).drop(while: { $0 == "/" }))
        snapshot[relative] = try FileHash.sha256(of: url)
    }
    return snapshot
}

func makeDate(_ year: Int, _ month: Int, _ day: Int, hour: Int = 12, timeZone: TimeZone = TimeZone(identifier: "UTC")!) -> Date {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = timeZone
    return calendar.date(from: DateComponents(year: year, month: month, day: day, hour: hour))!
}

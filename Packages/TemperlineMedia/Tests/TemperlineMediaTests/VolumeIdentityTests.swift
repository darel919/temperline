// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import TemperlineMedia
import Testing

@Test func cardsWithoutAVolumeUUIDAreStillToldApart() {
    func identity(_ uuid: String?, created: TimeInterval) -> VolumeIdentity {
        VolumeIdentity(
            reportedUUID: uuid, name: "NO NAME", capacity: 8_000_000_000,
            created: Date(timeIntervalSince1970: created))
    }
    let zeros = "00000000-0000-0000-0000-000000000000"
    #expect(identity(nil, created: 100).isSameVolume(as: identity(zeros, created: 100)))
    #expect(!identity(nil, created: 100).isSameVolume(as: identity(nil, created: 200)))
    #expect(identity("A1B2", created: 100).uuid == "A1B2")
}

@Test func diskutilZeroUUIDCountsAsNoUUID() throws {
    let directory = FileManager.default.temporaryDirectory
        .appending(path: "temperline-diskutil-\(UUID().uuidString)", directoryHint: .isDirectory)
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: directory) }
    let tool = directory.appending(path: "diskutil")
    let script = """
        #!/bin/sh
        echo '<plist version="1.0"><dict>
        <key>DeviceIdentifier</key><string>disk9s1</string>
        <key>ParentWholeDisk</key><string>disk9</string>
        <key>VolumeUUID</key><string>00000000-0000-0000-0000-000000000000</string>
        </dict></plist>'
        """
    try script.write(to: tool, atomically: true, encoding: .utf8)
    try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: tool.path)
    let target = try DiskUtilLocator(executable: tool).disk(forMountedVolume: directory)
    #expect(target.volumeUUID == nil)
}

// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import Testing

@testable import TemperlineMedia

private func item(_ status: QueueItemStatus) -> QueueItem {
    QueueItem(source: URL(fileURLWithPath: "/clip.mpg"), status: status)
}

@Test func onlyTheSelectionConvertsAndNothingSelectedMeansEverything() {
    let items = [item(.pending), item(.pending), item(.alreadyConverted), item(.cancelled)]

    #expect(
        ConversionScope.targets(in: items, selection: []).map(\.id)
            == [items[0].id, items[1].id, items[3].id])
    #expect(
        ConversionScope.targets(in: items, selection: [items[1].id, items[2].id]).map(\.id)
            == [items[1].id])
}

@Test func finishedClipsConvertAgainOnlyWhenSelected() {
    let items = [item(.alreadyConverted), item(.alreadyConverted)]

    #expect(ConversionScope.targets(in: items, selection: []).isEmpty)
    #expect(
        ConversionScope.targets(in: items, selection: [items[1].id]).map(\.id) == [items[1].id])
}

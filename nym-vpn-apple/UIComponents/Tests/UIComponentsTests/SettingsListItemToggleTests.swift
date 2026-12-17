#if os(macOS)
import AppKit
import SwiftUI
import XCTest
@testable import UIComponents

@MainActor
final class SettingsListItemToggleTests: XCTestCase {
    func testSwitchFollowsValueChangedOutsideTheView() {
        var isOn = true
        let row = SettingsListRow(
            id: "row",
            accessory: .toggle(isOn: Binding(get: { isOn }, set: { isOn = $0 })),
            title: "Row",
            action: {}
        )
        let trigger = RenderTrigger()
        let host = NSHostingView(rootView: Host(trigger: trigger, row: row))
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 400, height: 100), styleMask: [.titled], backing: .buffered, defer: false)
        window.contentView = host
        window.orderFront(nil)
        spin()
        XCTAssertEqual(firstSwitch(in: host)?.state, .on)

        isOn = false
        trigger.objectWillChange.send()
        spin()

        XCTAssertEqual(firstSwitch(in: host)?.state, .off)
    }
}

private final class RenderTrigger: ObservableObject {}

private struct Host: View {
    @ObservedObject var trigger: RenderTrigger
    let row: SettingsListItemViewModel

    var body: some View {
        SettingsListItem(viewModel: row).frame(width: 400)
    }
}

private extension SettingsListItemToggleTests {
    func spin() {
        RunLoop.main.run(until: Date().addingTimeInterval(0.5))
    }

    func firstSwitch(in view: NSView) -> NSSwitch? {
        (view as? NSSwitch) ?? view.subviews.lazy.compactMap { self.firstSwitch(in: $0) }.first
    }
}
#endif

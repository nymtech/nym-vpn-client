#if os(macOS)
import AppKit
import SwiftUI
import XCTest
import UIComponents
@testable import Settings

/// Toggling ad blocking rewrites that row's subtitle in place, then the settings screen redraws.
/// A row id that depended on the subtitle changed while SwiftUI held it and crashed the list with
/// "Duplicate keys of type 'SettingsSearchSection' were found in a Dictionary".
@MainActor
final class SettingsListIdentityTests: XCTestCase {
    private final class Model: ObservableObject {
        @Published var sections: [SettingsSection<AppSettingsSectionKind>]
        let query: String

        init(sections: [SettingsSection<AppSettingsSectionKind>], query: String) {
            self.sections = sections
            self.query = query
        }
    }

    /// The settings list as SettingsView draws it.
    private struct Host: View {
        @ObservedObject var model: Model

        var body: some View {
            ScrollView {
                VStack(spacing: 0) {
                    ForEach(SettingsSearch.filter(model.sections, query: model.query), id: \.self) { section in
                        Text(section.kind.title ?? "")
                        SettingsList(
                            viewModel: SettingsListViewModel(
                                sections: [SettingsSection(kind: section.kind, viewModels: section.rows)]
                            )
                        )
                    }
                }
            }
        }
    }

    func testTogglingAdBlockingKeepsTheListAlive() {
        toggleAdBlocking(query: "")
    }

    func testTogglingAdBlockingWhileSearchingKeepsTheListAlive() {
        toggleAdBlocking(query: "block")
    }
}

private extension SettingsListIdentityTests {
    func row(_ title: String, _ subtitle: String? = nil) -> SettingsListItemViewModel {
        SettingsListItemViewModel(accessory: .arrow, title: title, subtitle: subtitle, action: {})
    }

    func toggleAdBlocking(query: String) {
        var isOn = false
        let adBlock = SettingsListItemViewModel(
            accessory: .toggle(isOn: Binding(get: { isOn }, set: { isOn = $0 })),
            title: "Block ads and trackers",
            subtitle: "Off",
            systemImageName: "exclamationmark.shield",
            action: {}
        )
        let model = Model(
            sections: [
                SettingsSection(kind: .protection, viewModels: [adBlock, row("Kill switch", "Always on"), row("Mixnet tuning")]),
                SettingsSection(kind: .connection, viewModels: [row("Anti-censorship"), row("Customize DNS")]),
                SettingsSection(kind: .app, viewModels: [row("Appearance")])
            ],
            query: query
        )
        let host = NSHostingView(rootView: Host(model: model))
        host.frame = CGRect(x: 0, y: 0, width: 400, height: 900)
        let window = NSWindow(contentRect: host.frame, styleMask: [.titled], backing: .buffered, defer: false)
        window.contentView = host
        host.layoutSubtreeIfNeeded()

        // a new subtitle on every step, so each redraw sees a different value than SwiftUI stored
        for step in 0..<40 {
            isOn.toggle()
            adBlock.subtitle = AttributedString(isOn ? "On \(step)" : "Off \(step)")
            model.objectWillChange.send()
            RunLoop.main.run(until: Date().addingTimeInterval(0.02))
            host.layoutSubtreeIfNeeded()
            host.display()
        }

        XCTAssertEqual(adBlock.subtitle.map { String($0.characters) }, "Off 39")
    }
}
#endif

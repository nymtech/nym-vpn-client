import SwiftUI
import UIComponents
import Theme

/// Nerd mode is a secret: its switch exists only as the answer to a search for "nerd", and stays
/// listed once it is on, so it can be turned off. It only adds detail on home; it never hides a setting.
enum NerdMode {
    private static let query = "nerd"

    static func isListed(isOn: Bool, query: String) -> Bool {
        isOn || query.range(of: Self.query, options: .caseInsensitive) != nil
    }
}

extension SettingsViewModel {
    func nerdModeRow() -> SettingsListItemViewModel {
        SettingsListItemViewModel(
            accessory: .toggle(
                isOn: Binding(
                    get: { [appSettings] in appSettings.isNerdModeEnabled },
                    set: { [appSettings] newValue in appSettings.isNerdModeEnabled = newValue }
                )
            ),
            title: SettingsBlock.nerdMode.title,
            // below the row, not as a subtitle: the fixed row height would cut the sentence short
            multilineText: AttributedString("settings.nerdMode.subtitle".localizedString),
            systemImageName: "curlybraces",
            action: {}
        )
    }
}

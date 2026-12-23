import SwiftUI
import AppVersionProvider
import ConfigurationManager
import Device
import Theme

@MainActor public struct SettingsListViewModel<Kind: SettingsSectionKind> {
    let sections: [AnySettingsSection<Kind>]
    /// Subtitles shown in place of a row's own, by row id.
    let subtitleOverrides: [AnyHashable: String]

    public init(sections: [AnySettingsSection<Kind>], subtitleOverrides: [AnyHashable: String] = [:]) {
        self.sections = sections
        self.subtitleOverrides = subtitleOverrides
    }
}

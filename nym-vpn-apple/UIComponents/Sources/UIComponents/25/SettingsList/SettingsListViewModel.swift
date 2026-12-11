import SwiftUI
import AppVersionProvider
import ConfigurationManager
import Device
import Theme

@MainActor public struct SettingsListViewModel<Kind: SettingsSectionKind> {
    let sections: [AnySettingsSection<Kind>]

    public init(sections: [AnySettingsSection<Kind>]) {
        self.sections = sections
    }
}

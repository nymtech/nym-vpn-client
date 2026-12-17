import SwiftUI
import UIComponents
import Theme

extension SettingsViewModel {
    func connectionSection() -> AppSettingsSection {
        var viewModels = [SettingsListRow<ConnectionRow>]()
#if os(macOS)
        viewModels.append(
            SettingsListRow(
                id: ConnectionRow.ipv6,
                accessory: .toggle(
                    isOn: Binding(
                        get: { [vpnSettings = connectionManager.vpnSettings] in vpnSettings.isIPv6TrafficEnabled },
                        set: { [connectionManager] newValue in connectionManager.setIPv6TrafficEnabled(newValue) }
                    )
                ),
                title: "settings.ipv6.title".localizedString,
                subtitle: "settings.ipv6.subtitle".localizedString,
                imageName: "powerplug.portrait",
                action: {}
            )
        )
        viewModels.append(
            SettingsListRow(
                id: ConnectionRow.lanBypass,
                accessory: .toggle(
                    isOn: Binding(
                        get: { [vpnSettings = connectionManager.vpnSettings] in vpnSettings.isLanBypassEnabled },
                        set: { [connectionManager] newValue in connectionManager.setLanBypassEnabled(newValue) }
                    )
                ),
                title: "settings.lanBypass.title".localizedString,
                subtitle: "settings.lanBypass.subtitle".localizedString,
                imageName: "lan",
                action: {}
            )
        )
#endif
        viewModels.append(
            contentsOf: [
                SettingsListRow(
                    id: ConnectionRow.censorship,
                    accessory: .arrow,
                    title: "settings.censorship.title".localizedString,
                    imageName: "domain",
                    isHighlighted: highlight == .censorship,
                    searchKeywords: SearchKeywords.antiCensorship,
                    action: { [weak self] in
                        Task { @MainActor in
                            self?.navigate(to: .censorship)
                        }
                    }
                ),
                SettingsListRow(
                    id: ConnectionRow.profiles,
                    accessory: .arrow,
                    title: "settings.profiles.title".localizedString,
                    subtitle: "settings.profiles.subtitle".localizedString,
                    imageName: "profiles",
                    action: { [weak self] in
                        self?.navigate(to: .profiles)
                    }
                ),
                SettingsListRow(
                    id: ConnectionRow.dns,
                    accessory: .arrow,
                    title: "settings.dns.title".localizedString,
                    imageName: "dns",
                    isHighlighted: highlight == .dns,
                    action: { [weak self] in
                        Task { @MainActor in
                            self?.navigate(to: .dns)
                        }
                    }
                )
            ]
        )
        return AppSettingsSection(SettingsSection(viewModels: viewModels))
    }
}

private enum ConnectionRow: SettingsRowKind {
    static var sectionKind: AppSettingsSectionKind { .connection }

    case ipv6
    case lanBypass
    case censorship
    case profiles
    case dns
}

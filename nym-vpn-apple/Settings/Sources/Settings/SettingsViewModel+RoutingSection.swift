import SwiftUI
import UIComponents
import Theme

extension SettingsViewModel {
    /// macOS only; nil on iOS, which has none of these rows.
    func routingSection() -> AppSettingsSection? {
#if os(macOS)
        AppSettingsSection(
            SettingsSection(
                viewModels: [
                    SettingsListRow(
                        id: RoutingRow.splitTunnel,
                        accessory: .arrow,
                        title: "settings.splitTunnel".localizedString,
                        imageName: "arrow.trianglehead.branch",
                        isHighlighted: highlight == .splitTunnel,
                        action: { [weak self] in
                            self?.navigate(to: .splitTunnel)
                        }
                    ),
                    SettingsListRow(
                        id: RoutingRow.geoExclusion,
                        accessory: .arrow,
                        title: "settings.geoExclusion".localizedString,
                        subtitle: "settings.geoExclusion.subtitle".localizedString,
                        imageName: "pin",
                        badge: "general.beta".localizedString,
                        isHighlighted: highlight == .geoExclusion,
                        action: { [weak self] in
                            self?.navigate(to: .geoExclusion)
                        }
                    ),
                    SettingsListRow(
                        id: RoutingRow.proxy,
                        accessory: .arrow,
                        title: "settings.proxy.title".localizedString,
                        subtitle: "settings.proxy.subtitle".localizedString,
                        imageName: "proxy",
                        badge: "general.beta".localizedString,
                        searchKeywords: SearchKeywords.proxy,
                        action: { [weak self] in
                            Task { @MainActor in
                                self?.navigate(to: .proxy)
                            }
                        }
                    )
                ]
            )
        )
#else
        nil
#endif
    }
}

private enum RoutingRow: SettingsRowKind {
    static var sectionKind: AppSettingsSectionKind { .routing }

    case splitTunnel
    case geoExclusion
    case proxy
}

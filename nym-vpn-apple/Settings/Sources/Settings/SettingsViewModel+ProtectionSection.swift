import SwiftUI
import UIComponents
import Theme

extension SettingsViewModel {
    func protectionSection() -> AppSettingsSection {
        let adBlockViewModel = SettingsListRow(
            id: ProtectionRow.adBlock,
            accessory: .toggle(
                isOn: Binding(
                    get: { [vpnSettings = connectionManager.vpnSettings] in vpnSettings.isAdBlockerEnabled },
                    set: { [connectionManager] newValue in connectionManager.setAdBlocking(newValue) }
                )
            ),
            title: "settings.adblock.title".localizedString,
            subtitle: Self.adBlockSubtitle(isOn: connectionManager.vpnSettings.isAdBlockerEnabled),
            systemImageName: "exclamationmark.shield",
            action: {}
        )
        connectionManager.vpnSettings.$isAdBlockerEnabled
            .dropFirst()
            .receive(on: DispatchQueue.main)
            .sink { isOn in
                adBlockViewModel.subtitle = AttributedString(Self.adBlockSubtitle(isOn: isOn))
            }
            .store(in: &cancellables)

        return AppSettingsSection(
            SettingsSection(
                viewModels: [
                    adBlockViewModel,
                    SettingsListRow(
                        id: ProtectionRow.mixnetTuning,
                        accessory: .arrow,
                        title: "settings.mixnetTuning.title".localizedString,
                        subtitle: "settings.mixnetTuning.subtitle".localizedString,
                        systemImageName: "eye.slash",
                        isHighlighted: highlight == .mixnetTuning,
                        searchKeywords: SearchKeywords.mixnetTuning,
                        action: { [weak self] in
                            self?.navigate(to: .mixnetTuning)
                        }
                    ),
                    SettingsListRow(
                        id: ProtectionRow.killSwitch,
                        accessory: .empty,
                        title: "settings.killswitch.title".localizedString,
                        subtitle: "settings.killswitch.subtitle".localizedString,
                        systemImageName: "power",
                        isHoveredHighlightDisabled: true,
                        action: {}
                    )
                ]
            )
        )
    }
}

private extension SettingsViewModel {
    nonisolated static func adBlockSubtitle(isOn: Bool) -> String {
        isOn ? "settings.adblock.subtitle.on".localizedString : "settings.adblock.subtitle.off".localizedString
    }
}

private enum ProtectionRow: SettingsRowKind {
    static var sectionKind: AppSettingsSectionKind { .protection }

    case adBlock
    case killSwitch
    case mixnetTuning
}

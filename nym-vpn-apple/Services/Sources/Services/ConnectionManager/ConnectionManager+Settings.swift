import Foundation
import AppSettings
import ConnectionTypes
import Tunnels
#if os(macOS)
import GRPCManager
#endif

@MainActor
extension ConnectionManager {
    public func setGatewayIndependenceNotifications(_ enabled: Bool) {
        appSettings.serverFamilyRemindersEnabled = enabled
        Task {
#if os(iOS)
            try? await sendAfterPersistingConfig(.setGatewayIndependenceNotifications(enabled))
#elseif os(macOS)
            try? await grpcManager.setGatewayIndependenceNotifications(enabled)
#endif
        }
    }

    public func setCustomDns(_ dns: [String]) {
        appSettings.customDns = dns
        Task {
#if os(iOS)
            try? await sendAfterPersistingConfig(.setCustomDns(dns))
#elseif os(macOS)
            try? await grpcManager.setCustomDns(dnsServers: dns)
#endif
        }
    }

    public func setCustomDnsEnabled(_ enabled: Bool) {
        appSettings.isCustomDnsEnabled = enabled
        Task {
#if os(iOS)
            try? await sendAfterPersistingConfig(.setEnableCustomDns(enabled))
#elseif os(macOS)
            try? await grpcManager.setEnableCustomDns(enable: enabled)
#endif
        }
    }

    public func setTwoHop(_ enabled: Bool) {
        connectionType = enabled ? .wireguard : .mixnet5hop
        connectionConfig.enableTwoHop = enabled
        Task {
#if os(iOS)
            try? await sendAfterPersistingConfig(.setEnableTwoHop(enabled))
#elseif os(macOS)
            try? await grpcManager.setEnableTwoHop(enabled)
#endif
        }
    }

    public func setAdBlocking(_ enabled: Bool) {
        appSettings.isAdBlockerEnabled = enabled
        connectionConfig.enableAdBlocking = enabled
        Task {
#if os(iOS)
            try? await sendAfterPersistingConfig(.setEnableAdBlocking(enabled))
#elseif os(macOS)
            try? await grpcManager.setEnableAdBlocking(enabled)
#endif
        }
    }

    public func setBridgeMode(_ mode: BridgeModeSetting) {
        appSettings.bridgeMode = mode
        connectionConfig.bridgeMode = mode
        Task {
#if os(iOS)
            try? await sendAfterPersistingConfig(.setBridgeMode(mode))
#elseif os(macOS)
            try? await grpcManager.setBridgeMode(mode)
#endif
        }
    }

    public func setEntryGateway(_ entry: EntryGateway) {
        entryGateway = entry
        connectionConfig.entry = entry
        Task {
#if os(iOS)
            try? await sendAfterPersistingConfig(.setEntryPoint(entry))
#elseif os(macOS)
            try? await grpcManager.setEntryPoint(entry)
#endif
        }
    }

    public func setExitGateway(_ exit: ExitRouter) {
        exitRouter = exit
        connectionConfig.exit = exit
        Task {
#if os(iOS)
            try? await sendAfterPersistingConfig(.setExitPoint(exit))
#elseif os(macOS)
            try? await grpcManager.setExitPoint(exit)
#endif
        }
    }

    public func applyExplicitExit(_ exit: ExitRouter) {
        setExitGateway(exit)
    }

    public func setProfile(_ profile: ConnectionProfile) {
        entryGateway = profile.entry
        exitRouter = profile.exit
        connectionConfig.entry = profile.entry
        connectionConfig.exit = profile.exit
        connectionConfig.enableTwoHop = profile.enableTwoHop
        connectionConfig.stealthMode = profile.stealthMode
        connectionType = profile.enableTwoHop ? .wireguard : .mixnet5hop
        appSettings.isStealthApiEnabled = profile.stealthMode
        Task {
#if os(iOS)
            try? await sendAfterPersistingConfig(.setProfile(profile))
#elseif os(macOS)
            try? await grpcManager.setProfile(profile)
            await fetchDaemonConfig()
#endif
        }
    }

    public func setStealthApiEnabled(_ enabled: Bool) {
        appSettings.isStealthApiEnabled = enabled
        Task {
#if os(iOS)
            try? await sendAfterPersistingConfig(.setFrontingModeEnabled(enabled))
#elseif os(macOS)
            try? await grpcManager.setStealthApiEnabled(enabled)
#endif
        }
    }

    public func setTransportPreference(_ preference: TransportPreferenceSetting) {
        appSettings.transportPreference = preference
        Task {
#if os(iOS)
            try? await sendAfterPersistingConfig(.setTransportPreference(preference))
#elseif os(macOS)
            try? await grpcManager.setTransportPreference(preference)
#endif
        }
    }

    public func setLanBypassEnabled(_ enabled: Bool) {
        appSettings.isLanBypassEnabled = enabled
        connectionConfig.allowLan = enabled
        Task {
#if os(macOS)
            try? await grpcManager.setAllowLan(enabled)
#endif
        }
    }

    public func setIPv6TrafficEnabled(_ enabled: Bool) {
        appSettings.isIPv6TrafficEnabled = enabled
        connectionConfig.disableIpv6 = !enabled
        Task {
#if os(iOS)
            try? await sendAfterPersistingConfig(.setDisableIpv6(!enabled))
#elseif os(macOS)
            try? await grpcManager.setDisableIpv6(!enabled)
#endif
        }
    }

    public func setMixnetTuningConfig(_ config: MixnetTuningConfig) {
        connectionConfig.mixnetTuningConfig = config
        Task {
#if os(iOS)
            try? await sendAfterPersistingConfig(.setMixnetTrafficConfig(config))
#elseif os(macOS)
            try? await grpcManager.setMixnetTrafficConfig(config)
#endif
        }
    }

#if os(macOS)
    public func setSplitTunnelConfig(_ config: SplitTunnelConfig) {
        connectionConfig.splitTunnelConfig = config
        Task { try? await grpcManager.setSplitTunnelConfig(config) }
    }

    // nym-vpnd owns the data-sharing choices. The toggle moves at once; if nym-vpnd doesn't take the change,
    // it shows nym-vpnd's value again, or the previous value when nym-vpnd can't be read either.
    public func setNetworkStatistics(_ enabled: Bool) {
        let previous = appSettings.isStatisticsEnabled
        appSettings.isStatisticsEnabled = enabled
        dataSharingChangeCount += 1
        guard !isMockModeEnabled else { return }
        dataSharingSendsInFlight += 1
        Task {
            defer { dataSharingSendsInFlight -= 1 }
            var sent = enabled
            do {
                try await grpcManager.updateNetworkStatisticsIfNeeded(with: sent)
                // Quick toggles can land out of order: keep sending until the last one landed matches the toggle.
                while appSettings.isStatisticsEnabled != sent {
                    sent = appSettings.isStatisticsEnabled
                    try await grpcManager.updateNetworkStatisticsIfNeeded(with: sent)
                }
            } catch {
                let daemonValue = try? await grpcManager.isNetworkStatisticsEnabled()
                // A later toggle wins over this failed one.
                guard appSettings.isStatisticsEnabled == sent else { return }
                setIfChanged(\.isStatisticsEnabled, to: daemonValue ?? previous)
            }
        }
    }

    public func setErrorReporting(_ enabled: Bool) {
        let previous = appSettings.isErrorReportingOn
        appSettings.isErrorReportingOn = enabled
        dataSharingChangeCount += 1
        guard !isMockModeEnabled else { return }
        dataSharingSendsInFlight += 1
        Task {
            defer { dataSharingSendsInFlight -= 1 }
            var sent = enabled
            do {
                try await grpcManager.updateErrorReportingIfNeeded(with: sent)
                // Quick toggles can land out of order: keep sending until the last one landed matches the toggle.
                while appSettings.isErrorReportingOn != sent {
                    sent = appSettings.isErrorReportingOn
                    try await grpcManager.updateErrorReportingIfNeeded(with: sent)
                }
            } catch {
                let daemonValue = try? await grpcManager.isErrorReportingEnabled()
                guard appSettings.isErrorReportingOn == sent else { return }
                setIfChanged(\.isErrorReportingOn, to: daemonValue ?? previous)
            }
        }
    }

    func fetchDataSharingChoices() async {
        // Until the opt-outs are delivered, the daemon's value is the one being replaced.
        guard await sendOptOutsOnceAfterUpgrade() else { return }
        let changesBeforeRead = dataSharingChangeCount
        let sendsAtStart = dataSharingSendsInFlight
        let statistics = try? await grpcManager.isNetworkStatisticsEnabled()
        let errorReporting = try? await grpcManager.isErrorReportingEnabled()
        guard sendsAtStart == 0, dataSharingSendsInFlight == 0, dataSharingChangeCount == changesBeforeRead else { return }
        if let statistics {
            setIfChanged(\.isStatisticsEnabled, to: statistics)
        }
        if let errorReporting {
            setIfChanged(\.isErrorReportingOn, to: errorReporting)
        }
    }

    // Up to 2026.16 the app's choices never reached nym-vpnd, whose statistics default was on.
    // Once, send each choice the app holds as off. This never turns anything on.
    private func sendOptOutsOnceAfterUpgrade() async -> Bool {
        guard !appSettings.didSendDataSharingOptOuts else { return true }
        do {
            if try await grpcManager.isNetworkStatisticsEnabled(), !appSettings.isStatisticsEnabled {
                try await grpcManager.updateNetworkStatisticsIfNeeded(with: false)
            }
            if try await grpcManager.isErrorReportingEnabled(), !appSettings.isErrorReportingOn {
                try await grpcManager.updateErrorReportingIfNeeded(with: false)
            }
            appSettings.didSendDataSharingOptOuts = true
            return true
        } catch {
            // Not marked as sent: the next connect tries again.
            return false
        }
    }

    // Assigning an unchanged value still republishes, which restarts the app's Sentry SDK.
    private func setIfChanged(_ keyPath: ReferenceWritableKeyPath<AppSettings, Bool>, to value: Bool) {
        if appSettings[keyPath: keyPath] != value {
            appSettings[keyPath: keyPath] = value
        }
    }
#endif
}

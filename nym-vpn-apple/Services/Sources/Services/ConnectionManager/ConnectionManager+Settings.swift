import Foundation
import AppSettings
import ConnectionTypes
#if os(iOS)
import Tunnels
#elseif os(macOS)
import GRPCManager
#endif

@MainActor
extension ConnectionManager {
    public func setGatewayIndependenceNotifications(_ enabled: Bool) {
        appSettings.serverFamilyRemindersEnabled = enabled
        Task {
#if os(iOS)
            try? await sendAfterPersistingConfig { try await $0.setGatewayIndependenceNotifications(enabled) }
#elseif os(macOS)
            try? await grpcManager.setGatewayIndependenceNotifications(enabled)
#endif
        }
    }

    public func setCustomDns(_ dns: [String]) {
        vpnSettings.customDns = dns
        Task {
#if os(iOS)
            try? await sendAfterPersistingConfig { try await $0.setCustomDns(dns) }
#elseif os(macOS)
            try? await grpcManager.setCustomDns(dnsServers: dns)
#endif
        }
    }

    public func setCustomDnsEnabled(_ enabled: Bool) {
        vpnSettings.isCustomDnsEnabled = enabled
        Task {
#if os(iOS)
            try? await sendAfterPersistingConfig { try await $0.setEnableCustomDns(enabled) }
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
            try? await sendAfterPersistingConfig { try await $0.setEnableTwoHop(enabled) }
#elseif os(macOS)
            try? await grpcManager.setEnableTwoHop(enabled)
#endif
        }
    }

    public func setAdBlocking(_ enabled: Bool) {
        vpnSettings.isAdBlockerEnabled = enabled
        Task {
#if os(iOS)
            try? await sendAfterPersistingConfig { try await $0.setEnableAdBlocking(enabled) }
#elseif os(macOS)
            try? await grpcManager.setEnableAdBlocking(enabled)
#endif
        }
    }

    public func setBridgeMode(_ mode: BridgeModeSetting) {
        vpnSettings.bridgeMode = mode
        Task {
#if os(iOS)
            try? await sendAfterPersistingConfig { try await $0.setBridgeMode(mode) }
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
            try? await sendAfterPersistingConfig { try await $0.setEntryPoint(entry) }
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
            try? await sendAfterPersistingConfig { try await $0.setExitPoint(exit) }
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
        connectionType = profile.enableTwoHop ? .wireguard : .mixnet5hop
        vpnSettings.isStealthApiEnabled = profile.stealthMode
        Task {
#if os(iOS)
            try? await sendAfterPersistingConfig { try await $0.setProfile(profile) }
#elseif os(macOS)
            try? await grpcManager.setProfile(profile)
#endif
        }
    }

    public func setStealthApiEnabled(_ enabled: Bool) {
        vpnSettings.isStealthApiEnabled = enabled
        Task {
#if os(iOS)
            try? await sendAfterPersistingConfig { try await $0.setFrontingModeEnabled(enabled) }
#elseif os(macOS)
            try? await grpcManager.setStealthApiEnabled(enabled)
#endif
        }
    }

    public func setTransportPreference(_ preference: TransportPreferenceSetting) {
        vpnSettings.transportPreference = preference
        Task {
#if os(iOS)
            try? await sendAfterPersistingConfig { try await $0.setTransportPreference(preference) }
#elseif os(macOS)
            try? await grpcManager.setTransportPreference(preference)
#endif
        }
    }

    public func setLanBypassEnabled(_ enabled: Bool) {
        vpnSettings.isLanBypassEnabled = enabled
#if os(macOS)
        Task {
            try? await grpcManager.setAllowLan(enabled)
        }
#endif
    }

    public func setIPv6TrafficEnabled(_ enabled: Bool) {
        vpnSettings.isIPv6TrafficEnabled = enabled
        Task {
#if os(iOS)
            try? await sendAfterPersistingConfig { try await $0.setDisableIpv6(!enabled) }
#elseif os(macOS)
            try? await grpcManager.setDisableIpv6(!enabled)
#endif
        }
    }

    public func setMixnetTuningConfig(_ config: MixnetTuningConfig) {
        connectionConfig.mixnetTuningConfig = config
        Task {
#if os(iOS)
            try? await sendAfterPersistingConfig { try await $0.setMixnetTrafficConfig(config) }
#elseif os(macOS)
            try? await grpcManager.setMixnetTrafficConfig(config)
#endif
        }
    }

    public func setStatisticsEnabled(_ enabled: Bool) {
        vpnSettings.isStatisticsEnabled = enabled
        Task {
#if os(iOS)
            try? await sendAfterPersistingConfig { try await $0.setNetworkStatisticsEnabled(enabled) }
#elseif os(macOS)
            try? await grpcManager.setNetworkStatisticsEnabled(enabled)
#endif
        }
    }

    public func setSentryEnabled(_ enabled: Bool) {
        vpnSettings.isSentryEnabled = enabled
#if os(macOS)
        Task {
            try? await grpcManager.setSentryEnabled(enabled)
        }
#endif
    }

#if os(macOS)
    public func setSplitTunnelConfig(_ config: SplitTunnelConfig) {
        connectionConfig.splitTunnelConfig = config
        Task { try? await grpcManager.setSplitTunnelConfig(config) }
    }
#endif
}

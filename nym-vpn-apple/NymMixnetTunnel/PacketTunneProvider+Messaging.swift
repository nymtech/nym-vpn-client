import Foundation
import ConnectionTypes
import ErrorReason
import NymVPNLib
import TunnelMixnet
import Tunnels
import TunnelStatus

extension PacketTunnelProvider {
    // swiftlint:disable:next function_body_length
    override func handleAppMessage(_ messageData: Data) async -> Data? {
        guard let message = try? TunnelProviderMessage(messageData: messageData)
        else {
            return nil
        }
        switch message {
        case .status:
            return await handleStatusMessage()

        case let .setProfile(profile):
            await runCommand { try await $0.setProfile(profile: profile.toCoreProfile()) }
            return nil

        case let .setCustomDns(addrs):
            await runCommand {
                try await $0.setCustomDns(dnsServers: [DnsServer](plainDnsAddresses: addrs))
            }
            return nil

        case let .setEnableCustomDns(enabled):
            await runCommand { try await $0.setEnableCustomDns(enableCustomDns: enabled) }
            return nil

        case let .setEnableTwoHop(enabled):
            await runCommand { try await $0.setEnableTwoHop(enableTwoHop: enabled) }
            return nil

        case let .setEnableAdBlocking(enabled):
            await runCommand { try await $0.setEnableAdBlocking(enableAdBlocking: enabled) }
            return nil

        case let .setBridgeMode(mode):
            await runCommand { try await $0.setBridgeMode(bridgeMode: mode.bridgeMode) }
            return nil

        case let .setEntryPoint(entry):
            await runCommand { try await $0.setEntryPoint(entryPoint: entry.entryPoint) }
            return nil

        case let .setExitPoint(exit):
            await runCommand { try await $0.setExitPoint(exitPoint: exit.exitPoint) }
            return nil

        case let .setFrontingModeEnabled(enabled):
            await runCommand {
                try await $0.setFrontingMode(frontingMode: enabled ? .always : .onRetry)
            }
            return nil

        case let .setTransportPreference(preference):
            await runCommand {
                try await $0.setTransportPreference(transportPreference: preference.bridgeTransport)
            }
            return nil

        case let .setDisableIpv6(disabled):
            await runCommand { try await $0.setDisableIpv6(disableIpv6: disabled) }
            return nil

        case let .setMixnetTrafficConfig(config):
            await runCommand {
                try await $0.setMixnetTrafficConfig(
                    mixnetTrafficConfig: config.mixnetTrafficConfig()
                )
            }
            return nil

        case let .setGatewayIndependence(isEnabled):
            await runCommand {
                try await $0.setEnableGatewayIndependence(enableGatewayIndependence: isEnabled)
            }
            if !isEnabled {
                // handle_set_enable_gateway_independence in vpn service
                // calls self.update_tunnel_settings_with_throttle();
                // Throttle == 1 sec
                try? await Task.sleep(for: .seconds(1.2))

                // Suspend path: pre-flight is waiting → resume it (startTunnel
                // then proceeds to connectTunnel).
                let resumedPreflight = await tunnelActor.resumeRelaxConsent()
                if !resumedPreflight {
                    await tunnelActor.clearError()
                    await runCommand {
                        _ = try await $0.connectTunnel()
                    }
                }
            }
            return nil

        case let .setGatewayIndependenceNotifications(enabled):
            await runCommand {
                try await $0.setGatewayIndependenceNotifications(enableNotifications: enabled)
            }
            return nil
        }
    }
}

private extension PacketTunnelProvider {
    func runCommand(_ block: @Sendable (NymVpnServiceCommandSender) async throws -> Void) async {
        do {
            _ = try await tunnelActor.withCommandSender(block)
        } catch {
            logger.error("Tunnel command failed: \(error.localizedDescription)")
        }
    }

    func handleStatusMessage() async -> Data? {
        guard let tunnelState = await tunnelActor.tunnelState else { return nil }
        do {
            let encoder = JSONEncoder()
            encoder.dateEncodingStrategy = .iso8601
            return try encoder.encode(TunnelStatus2(tunnelState))
        } catch {
            logger.error("AppMessage: \(error.localizedDescription)")
            return nil
        }
    }
}

private extension TunnelStatus2 {
    init(_ tunnelState: TunnelState) {
        switch tunnelState {
        case .disconnected:
            self = .disconnected
        case let .connecting(_, state, _, _, _):
            self = .connecting(state)
        case let .connected(connectionData):
            self = .connected(connectionData)
        case let .disconnecting(afterDisconnect):
            self = .disconnecting(afterDisconnect)
        case let .error(reason):
            self = .error(reason)
        case let .offline(reconnect):
            self = .offline(reconnect: reconnect)
        }
    }
}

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
            return await runCommand { try await $0.setProfile(profile: profile.toCoreProfile()) }

        case let .setCustomDns(addrs):
            return await runCommand {
                try await $0.setCustomDns(dnsServers: [DnsServer](plainDnsAddresses: addrs))
            }

        case let .setEnableCustomDns(enabled):
            return await runCommand { try await $0.setEnableCustomDns(enableCustomDns: enabled) }

        case let .setEnableTwoHop(enabled):
            return await runCommand { try await $0.setEnableTwoHop(enableTwoHop: enabled) }

        case let .setEnableAdBlocking(enabled):
            return await runCommand { try await $0.setEnableAdBlocking(enableAdBlocking: enabled) }

        case let .setBridgeMode(mode):
            return await runCommand { try await $0.setBridgeMode(bridgeMode: mode.bridgeMode) }

        case let .setEntryPoint(entry):
            return await runCommand { try await $0.setEntryPoint(entryPoint: entry.entryPoint) }

        case let .setExitPoint(exit):
            return await runCommand { try await $0.setExitPoint(exitPoint: exit.exitPoint) }

        case let .setFrontingModeEnabled(enabled):
            return await runCommand {
                try await $0.setFrontingMode(frontingMode: enabled ? .always : .onRetry)
            }

        case let .setTransportPreference(preference):
            return await runCommand {
                try await $0.setTransportPreference(transportPreference: preference.bridgeTransport)
            }

        case let .setDisableIpv6(disabled):
            return await runCommand { try await $0.setDisableIpv6(disableIpv6: disabled) }

        case let .setMixnetTrafficConfig(config):
            return await runCommand {
                try await $0.setMixnetTrafficConfig(
                    mixnetTrafficConfig: config.mixnetTrafficConfig()
                )
            }

        case let .setGatewayIndependence(isEnabled):
            let reply = await runCommand {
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
                    _ = await runCommand {
                        _ = try await $0.connectTunnel()
                    }
                }
            }
            return reply

        case let .setGatewayIndependenceNotifications(enabled):
            return await runCommand {
                try await $0.setGatewayIndependenceNotifications(enableNotifications: enabled)
            }

        case let .setNetworkStatisticsEnabled(enabled):
            return await runCommand { try await $0.setNetworkStatsEnabled(enabled: enabled) }
        }
    }
}

private extension PacketTunnelProvider {
    func runCommand(_ block: @Sendable (NymVpnServiceCommandSender) async throws -> Void) async -> Data? {
        let reply: TunnelProviderReply<EmptyTunnelProviderReply>
        do {
            _ = try await tunnelActor.withCommandSender(block)
            reply = .success(EmptyTunnelProviderReply())
        } catch {
            logger.error("Tunnel command failed: \(error.localizedDescription)")
            reply = .failure(error.localizedDescription)
        }
        return encodeReply(reply)
    }

    func handleStatusMessage() async -> Data? {
        let reply: TunnelProviderReply<TunnelStatus> = if let tunnelStatus = await tunnelActor.tunnelStatus {
            .success(tunnelStatus)
        } else {
            .failure("Tunnel state is not available")
        }
        return encodeReply(reply)
    }

    func encodeReply<Value>(_ reply: TunnelProviderReply<Value>) -> Data? {
        do {
            return try reply.encode()
        } catch {
            logger.error("AppMessage: \(error.localizedDescription)")
            return nil
        }
    }
}

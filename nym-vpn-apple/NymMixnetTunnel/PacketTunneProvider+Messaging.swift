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
        let connectingAddress = await tunnelActor.connectingAddress
        do {
            let encoder = JSONEncoder()
            encoder.dateEncodingStrategy = .iso8601
            return try encoder.encode(TunnelStateResponse(tunnelState, connectingAddress: connectingAddress))
        } catch {
            logger.error("AppMessage: \(error.localizedDescription)")
            return nil
        }
    }
}

private extension TunnelStateResponse {
    init(_ tunnelState: TunnelState, connectingAddress: ConnectingAddress?) {
        switch tunnelState {
        case .disconnected:
            self = .disconnected
        case let .connecting(
            retryAttempt: attempt,
            state: establishConnectionState,
            selectorFallbackState: _, // todo: must be used
            tunnelType: tunnelType,
            connectionData: connectionData
        ):
            self = .connecting(
                retryAttempt: Int(attempt),
                state: TunnelConnectingState(with: establishConnectionState),
                connectionInfo: ConnectionInfoData(
                    entryGatewayId: connectionData?.entryGateway.id,
                    exitGatewayId: connectionData?.exitGateway.id,
                    tunnelType: ConnectionTunnelType(tunnelType),
                    bridgeTransport: connectionData?.tunnel?.bridgeTransportName,
                    connectingRoute: connectingAddress.map { ConnectingRoute($0.kind) }
                )
            )
        case let .connected(connectionData: connectionData):
            self = .connected(
                connectionInfo: ConnectionInfoData(
                    entryGatewayId: connectionData.entryGateway.id,
                    exitGatewayId: connectionData.exitGateway.id,
                    tunnelType: ConnectionTunnelType(connectionData.tunnel),
                    bridgeTransport: connectionData.tunnel.bridgeTransportName
                ),
                connectedAt: Date(timeIntervalSince1970: TimeInterval(connectionData.connectedAt))
            )
        case let .disconnecting(afterDisconnect: action):
            self = .disconnecting(afterDisconnect: AfterDisconnectAction.convert(from: action))
        case let .error(reason):
            self = .error(ErrorReason(with: reason))
        case let .offline(reconnect):
            self = .offline(reconnect: reconnect)
        }
    }
}

private extension ConnectionTunnelType {
    init(_ tunnelType: NymVPNLib.TunnelType) {
        switch tunnelType {
        case .mixnet:
            self = .mixnet
        case .wireguard:
            self = .wireguard
        }
    }

    init(_ data: TunnelConnectionData) {
        switch data {
        case .mixnet:
            self = .mixnet
        case .wireguard:
            self = .wireguard
        }
    }
}

private extension ConnectingRoute {
    init(_ kind: ConnectingAddressKind) {
        switch kind {
        case .main:
            self = .main
        case .front:
            self = .front
        case .relay:
            self = .relay
        }
    }
}

private extension AfterDisconnectAction {
    static func convert(from action: ActionAfterDisconnect) -> AfterDisconnectAction? {
        switch action {
        case .nothing, .error:
            nil
        case .reconnect:
            .reconnect
        case .offline:
            .offline
        }
    }
}

private extension TunnelConnectingState {
    init(with establishConnectionState: EstablishConnectionState) {
        switch establishConnectionState {
        case .resolvingApiAddresses:
            self = .resolvingApiAddresses
        case .awaitingAccountReadiness:
            self = .awaitingAccountReadiness
        case .awaitingCredentialsAvailability:
            self = .awaitingCredentialsAvailability
        case .refreshingGateways:
            self = .refreshingGateways
        case .selectingGateways:
            self = .selectingGateways
        case .connectingTunnel:
            self = .connectingTunnel
        case .registeringWithGateways:
            self = .registeringWithGateways
        }
    }
}

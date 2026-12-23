import NetworkExtension
import NymVPNLib

public struct ConnectingState: Equatable, Codable {
    public let retryAttempt: UInt32
    public let state: EstablishConnectionState
    public let selectorFallbackState: SelectorFallbackState
    public let tunnelType: TunnelType
    public let connectionData: EstablishConnectionData?
    public var apiRoute: ApiRoute?
}

public enum TunnelStatus: Equatable, Codable {
    case connecting(ConnectingState?)
    case connected(ConnectionData?)
    case disconnected
    case disconnecting(ActionAfterDisconnect)
    case error(ErrorStateReason)
    case offline(reconnect: Bool)
    case unknown

    public init(_ tunnelState: TunnelState, apiRoute: ApiRoute? = nil) {
        switch tunnelState {
        case .disconnected:
            self = .disconnected
        case let .connecting(retryAttempt, state, selectorFallbackState, tunnelType, connectionData):
            self = .connecting(
                ConnectingState(
                    retryAttempt: retryAttempt,
                    state: state,
                    selectorFallbackState: selectorFallbackState,
                    tunnelType: tunnelType,
                    connectionData: connectionData,
                    apiRoute: apiRoute
                )
            )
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

    public var apiRoute: ApiRoute? {
        if case let .connecting(state) = self { state?.apiRoute } else { nil }
    }

    public var isConnected: Bool {
        if case .connected = self { true } else { false }
    }

    public var isConnecting: Bool {
        if case .connecting = self { true } else { false }
    }

    public var isDisconnecting: Bool {
        if case .disconnecting = self { true } else { false }
    }

    public var isReconnecting: Bool {
        self == .disconnecting(.reconnect)
    }

    public var isError: Bool {
        if case .error = self { true } else { false }
    }
}

extension ConnectionData: @retroactive Codable {
    private enum CodingKeys: String, CodingKey {
        case entryGateway
        case exitGateway
        case connectedAt
        case tunnel
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        self.init(
            entryGateway: try container.decode(GatewayLightInfo.self, forKey: .entryGateway),
            exitGateway: try container.decode(GatewayLightInfo.self, forKey: .exitGateway),
            connectedAt: try container.decode(Int64.self, forKey: .connectedAt),
            tunnel: try container.decode(TunnelConnectionData.self, forKey: .tunnel)
        )
    }

    public func encode(to encoder: Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(entryGateway, forKey: .entryGateway)
        try container.encode(exitGateway, forKey: .exitGateway)
        try container.encode(connectedAt, forKey: .connectedAt)
        try container.encode(tunnel, forKey: .tunnel)
    }
}

extension ConnectionData {
    public var connectedAtDate: Date {
        Date(timeIntervalSince1970: TimeInterval(connectedAt))
    }
}

extension ActionAfterDisconnect: @retroactive Codable {
    private enum Value: Int, Codable {
        case nothing
        case reconnect
        case offline
        case error
    }

    public init(from decoder: Decoder) throws {
        switch try decoder.singleValueContainer().decode(Value.self) {
        case .nothing:
            self = .nothing
        case .reconnect:
            self = .reconnect
        case .offline:
            self = .offline
        case .error:
            self = .error
        }
    }

    public func encode(to encoder: Encoder) throws {
        let value: Value = switch self {
        case .nothing:
            .nothing
        case .reconnect:
            .reconnect
        case .offline:
            .offline
        case .error:
            .error
        }
        var container = encoder.singleValueContainer()
        try container.encode(value)
    }
}

extension ErrorStateReason: @retroactive Codable {
    private enum CodingKeys: String, CodingKey {
        case reason
        case `internal`
    }

    private enum Value: Int, Codable {
        case setFirewallPolicy
        case setRouting
        case setDns
        case tunDevice
        case tunnelProvider
        case setLocalDnsResolverConfig
        case ipv6Unavailable
        case sameEntryAndExitGateway
        case performantEntryGatewayUnavailable
        case performantExitGatewayUnavailable
        case invalidEntryGatewayIdentity
        case invalidExitGatewayIdentity
        case entryGatewayHasNoBridge
        case invalidEntryGatewayCountry
        case invalidExitGatewayCountry
        case credentialWastedOnEntryGateway
        case credentialWastedOnExitGateway
        case bandwidthExceeded
        case credentialFetchingFailed
        case noCredentialAvailable
        case inactiveAccount
        case inactiveSubscription
        case maxDevicesReached
        case deviceLoggedOut
        case needFullDiskPermissions
        case splitTunnel
        case needsRelaxedIndependenceCriteria
        case needsDeviceLocation
        case connectionAttemptsExceeded
        case deviceNotRegistered
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        if let message = try container.decodeIfPresent(String.self, forKey: .internal) {
            self = .internal(message)
        } else {
            switch try container.decode(Value.self, forKey: .reason) {
            case .setFirewallPolicy:
                self = .setFirewallPolicy
            case .setRouting:
                self = .setRouting
            case .setDns:
                self = .setDns
            case .tunDevice:
                self = .tunDevice
            case .tunnelProvider:
                self = .tunnelProvider
            case .setLocalDnsResolverConfig:
                self = .setLocalDnsResolverConfig
            case .ipv6Unavailable:
                self = .ipv6Unavailable
            case .sameEntryAndExitGateway:
                self = .sameEntryAndExitGateway
            case .performantEntryGatewayUnavailable:
                self = .performantEntryGatewayUnavailable
            case .performantExitGatewayUnavailable:
                self = .performantExitGatewayUnavailable
            case .invalidEntryGatewayIdentity:
                self = .invalidEntryGatewayIdentity
            case .invalidExitGatewayIdentity:
                self = .invalidExitGatewayIdentity
            case .entryGatewayHasNoBridge:
                self = .entryGatewayHasNoBridge
            case .invalidEntryGatewayCountry:
                self = .invalidEntryGatewayCountry
            case .invalidExitGatewayCountry:
                self = .invalidExitGatewayCountry
            case .credentialWastedOnEntryGateway:
                self = .credentialWastedOnEntryGateway
            case .credentialWastedOnExitGateway:
                self = .credentialWastedOnExitGateway
            case .bandwidthExceeded:
                self = .bandwidthExceeded
            case .credentialFetchingFailed:
                self = .credentialFetchingFailed
            case .noCredentialAvailable:
                self = .noCredentialAvailable
            case .inactiveAccount:
                self = .inactiveAccount
            case .inactiveSubscription:
                self = .inactiveSubscription
            case .maxDevicesReached:
                self = .maxDevicesReached
            case .deviceLoggedOut:
                self = .deviceLoggedOut
            case .needFullDiskPermissions:
                self = .needFullDiskPermissions
            case .splitTunnel:
                self = .splitTunnel
            case .needsRelaxedIndependenceCriteria:
                self = .needsRelaxedIndependenceCriteria
            case .needsDeviceLocation:
                self = .needsDeviceLocation
            case .connectionAttemptsExceeded:
                self = .connectionAttemptsExceeded
            case .deviceNotRegistered:
                self = .deviceNotRegistered
            }
        }
    }

    public func encode(to encoder: Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        let value: Value? = switch self {
        case .setFirewallPolicy:
            .setFirewallPolicy
        case .setRouting:
            .setRouting
        case .setDns:
            .setDns
        case .tunDevice:
            .tunDevice
        case .tunnelProvider:
            .tunnelProvider
        case .setLocalDnsResolverConfig:
            .setLocalDnsResolverConfig
        case .ipv6Unavailable:
            .ipv6Unavailable
        case .sameEntryAndExitGateway:
            .sameEntryAndExitGateway
        case .performantEntryGatewayUnavailable:
            .performantEntryGatewayUnavailable
        case .performantExitGatewayUnavailable:
            .performantExitGatewayUnavailable
        case .invalidEntryGatewayIdentity:
            .invalidEntryGatewayIdentity
        case .invalidExitGatewayIdentity:
            .invalidExitGatewayIdentity
        case .entryGatewayHasNoBridge:
            .entryGatewayHasNoBridge
        case .invalidEntryGatewayCountry:
            .invalidEntryGatewayCountry
        case .invalidExitGatewayCountry:
            .invalidExitGatewayCountry
        case .credentialWastedOnEntryGateway:
            .credentialWastedOnEntryGateway
        case .credentialWastedOnExitGateway:
            .credentialWastedOnExitGateway
        case .bandwidthExceeded:
            .bandwidthExceeded
        case .credentialFetchingFailed:
            .credentialFetchingFailed
        case .noCredentialAvailable:
            .noCredentialAvailable
        case .inactiveAccount:
            .inactiveAccount
        case .inactiveSubscription:
            .inactiveSubscription
        case .maxDevicesReached:
            .maxDevicesReached
        case .deviceLoggedOut:
            .deviceLoggedOut
        case .needFullDiskPermissions:
            .needFullDiskPermissions
        case .splitTunnel:
            .splitTunnel
        case .needsRelaxedIndependenceCriteria:
            .needsRelaxedIndependenceCriteria
        case .needsDeviceLocation:
            .needsDeviceLocation
        case .connectionAttemptsExceeded:
            .connectionAttemptsExceeded
        case .deviceNotRegistered:
            .deviceNotRegistered
        case .internal:
            nil
        }
        if let value {
            try container.encode(value, forKey: .reason)
        }
        if case let .internal(message) = self {
            try container.encode(message, forKey: .internal)
        }
    }
}

extension EstablishConnectionState: @retroactive Codable {
    private enum Value: Int, Codable {
        case resolvingApiAddresses
        case awaitingAccountReadiness
        case awaitingCredentialsAvailability
        case refreshingGateways
        case selectingGateways
        case registeringWithGateways
        case connectingTunnel
    }

    public init(from decoder: Decoder) throws {
        switch try decoder.singleValueContainer().decode(Value.self) {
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
        case .registeringWithGateways:
            self = .registeringWithGateways
        case .connectingTunnel:
            self = .connectingTunnel
        }
    }

    public func encode(to encoder: Encoder) throws {
        let value: Value = switch self {
        case .resolvingApiAddresses:
            .resolvingApiAddresses
        case .awaitingAccountReadiness:
            .awaitingAccountReadiness
        case .awaitingCredentialsAvailability:
            .awaitingCredentialsAvailability
        case .refreshingGateways:
            .refreshingGateways
        case .selectingGateways:
            .selectingGateways
        case .registeringWithGateways:
            .registeringWithGateways
        case .connectingTunnel:
            .connectingTunnel
        }
        var container = encoder.singleValueContainer()
        try container.encode(value)
    }
}

extension SelectorFallbackState: @retroactive Codable {
    private enum CodingKeys: String, CodingKey {
        case entryFallback
        case exitFallback
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        self.init(
            entryFallback: try container.decode(Bool.self, forKey: .entryFallback),
            exitFallback: try container.decode(Bool.self, forKey: .exitFallback)
        )
    }

    public func encode(to encoder: Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(entryFallback, forKey: .entryFallback)
        try container.encode(exitFallback, forKey: .exitFallback)
    }
}

extension TunnelType: @retroactive Codable {
    private enum Value: Int, Codable {
        case mixnet
        case wireguard
    }

    public init(from decoder: Decoder) throws {
        switch try decoder.singleValueContainer().decode(Value.self) {
        case .mixnet:
            self = .mixnet
        case .wireguard:
            self = .wireguard
        }
    }

    public func encode(to encoder: Encoder) throws {
        let value: Value = switch self {
        case .mixnet:
            .mixnet
        case .wireguard:
            .wireguard
        }
        var container = encoder.singleValueContainer()
        try container.encode(value)
    }
}

extension EstablishConnectionData: @retroactive Codable {
    private enum CodingKeys: String, CodingKey {
        case entryGateway
        case exitGateway
        case tunnel
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        self.init(
            entryGateway: try container.decode(GatewayLightInfo.self, forKey: .entryGateway),
            exitGateway: try container.decode(GatewayLightInfo.self, forKey: .exitGateway),
            tunnel: try container.decodeIfPresent(TunnelConnectionData.self, forKey: .tunnel)
        )
    }

    public func encode(to encoder: Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(entryGateway, forKey: .entryGateway)
        try container.encode(exitGateway, forKey: .exitGateway)
        try container.encodeIfPresent(tunnel, forKey: .tunnel)
    }
}

extension GatewayLightInfo: @retroactive Codable {
    private enum CodingKeys: String, CodingKey {
        case id
        case countryCode
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        self.init(
            id: try container.decode(String.self, forKey: .id),
            countryCode: try container.decodeIfPresent(String.self, forKey: .countryCode)
        )
    }

    public func encode(to encoder: Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(id, forKey: .id)
        try container.encodeIfPresent(countryCode, forKey: .countryCode)
    }
}

extension TunnelConnectionData: @retroactive Codable {
    private enum CodingKeys: String, CodingKey {
        case mixnet
        case wireguard
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        if let data = try container.decodeIfPresent(MixnetConnectionData.self, forKey: .mixnet) {
            self = .mixnet(data)
        } else if let data = try container.decodeIfPresent(WireguardConnectionData.self, forKey: .wireguard) {
            self = .wireguard(data)
        } else {
            throw DecodingError.dataCorrupted(
                DecodingError.Context(codingPath: decoder.codingPath, debugDescription: "Unknown tunnel connection data")
            )
        }
    }

    public func encode(to encoder: Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case let .mixnet(data):
            try container.encode(data, forKey: .mixnet)
        case let .wireguard(data):
            try container.encode(data, forKey: .wireguard)
        }
    }
}

extension MixnetConnectionData: @retroactive Codable {
    private enum CodingKeys: String, CodingKey {
        case nymAddress
        case exitIpr
        case entryIp
        case exitIp
        case ipv4
        case ipv6
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        self.init(
            nymAddress: try container.decode(NymAddress.self, forKey: .nymAddress),
            exitIpr: try container.decode(NymAddress.self, forKey: .exitIpr),
            entryIp: try container.decode(String.self, forKey: .entryIp),
            exitIp: try container.decode(String.self, forKey: .exitIp),
            ipv4: try container.decode(String.self, forKey: .ipv4),
            ipv6: try container.decodeIfPresent(String.self, forKey: .ipv6)
        )
    }

    public func encode(to encoder: Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(nymAddress, forKey: .nymAddress)
        try container.encode(exitIpr, forKey: .exitIpr)
        try container.encode(entryIp, forKey: .entryIp)
        try container.encode(exitIp, forKey: .exitIp)
        try container.encode(ipv4, forKey: .ipv4)
        try container.encodeIfPresent(ipv6, forKey: .ipv6)
    }
}

extension WireguardConnectionData: @retroactive Codable {
    private enum CodingKeys: String, CodingKey {
        case entryBridgeAddr
        case entry
        case exit
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        self.init(
            entryBridgeAddr: try container.decodeIfPresent(BridgeAddress.self, forKey: .entryBridgeAddr),
            entry: try container.decode(WireguardNode.self, forKey: .entry),
            exit: try container.decode(WireguardNode.self, forKey: .exit)
        )
    }

    public func encode(to encoder: Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encodeIfPresent(entryBridgeAddr, forKey: .entryBridgeAddr)
        try container.encode(entry, forKey: .entry)
        try container.encode(exit, forKey: .exit)
    }
}

extension NymAddress: @retroactive Codable {
    private enum CodingKeys: String, CodingKey {
        case nymAddress
        case gatewayId
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        self.init(
            nymAddress: try container.decode(String.self, forKey: .nymAddress),
            gatewayId: try container.decode(String.self, forKey: .gatewayId)
        )
    }

    public func encode(to encoder: Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(nymAddress, forKey: .nymAddress)
        try container.encode(gatewayId, forKey: .gatewayId)
    }
}

extension BridgeAddress: @retroactive Codable {
    private enum CodingKeys: String, CodingKey {
        case listenAddr
        case remoteAddr
        case transport
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        self.init(
            listenAddr: try container.decode(String.self, forKey: .listenAddr),
            remoteAddr: try container.decode(String.self, forKey: .remoteAddr),
            transport: try container.decode(BridgeTransport.self, forKey: .transport)
        )
    }

    public func encode(to encoder: Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(listenAddr, forKey: .listenAddr)
        try container.encode(remoteAddr, forKey: .remoteAddr)
        try container.encode(transport, forKey: .transport)
    }
}

extension BridgeTransport: @retroactive Codable {
    private enum Value: Int, Codable {
        case quic
        case tls
        case ssh
    }

    public init(from decoder: Decoder) throws {
        switch try decoder.singleValueContainer().decode(Value.self) {
        case .quic:
            self = .quic
        case .tls:
            self = .tls
        case .ssh:
            self = .ssh
        }
    }

    public func encode(to encoder: Encoder) throws {
        let value: Value = switch self {
        case .quic:
            .quic
        case .tls:
            .tls
        case .ssh:
            .ssh
        }
        var container = encoder.singleValueContainer()
        try container.encode(value)
    }
}

extension WireguardNode: @retroactive Codable {
    private enum CodingKeys: String, CodingKey {
        case endpoint
        case publicKey
        case privateIpv4
        case privateIpv6
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        self.init(
            endpoint: try container.decode(String.self, forKey: .endpoint),
            publicKey: try container.decode(String.self, forKey: .publicKey),
            privateIpv4: try container.decode(String.self, forKey: .privateIpv4),
            privateIpv6: try container.decodeIfPresent(String.self, forKey: .privateIpv6)
        )
    }

    public func encode(to encoder: Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(endpoint, forKey: .endpoint)
        try container.encode(publicKey, forKey: .publicKey)
        try container.encode(privateIpv4, forKey: .privateIpv4)
        try container.encodeIfPresent(privateIpv6, forKey: .privateIpv6)
    }
}

extension ApiRoute: @retroactive Codable {
    private enum Value: Int, Codable {
        case direct
        case front
        case relay
    }

    public init(from decoder: Decoder) throws {
        switch try decoder.singleValueContainer().decode(Value.self) {
        case .direct:
            self = .direct
        case .front:
            self = .front
        case .relay:
            self = .relay
        }
    }

    public func encode(to encoder: Encoder) throws {
        let value: Value = switch self {
        case .direct:
            .direct
        case .front:
            .front
        case .relay:
            .relay
        }
        var container = encoder.singleValueContainer()
        try container.encode(value)
    }
}

extension ApiRoutes {
    /// One line is shown, for the more indirect of the two clients. Direct shows nothing.
    public var shown: ApiRoute? {
        if vpnApi == .relay || nymApi == .relay {
            return .relay
        }
        if vpnApi == .front || nymApi == .front {
            return .front
        }
        return nil
    }
}

extension ApiRoute {
    public var localizedStringKey: String? {
        self == .direct ? nil : "connectingRoute.\(self)"
    }
}

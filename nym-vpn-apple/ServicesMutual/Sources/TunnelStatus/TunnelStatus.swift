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

extension ConnectionData {
    public var connectedAtDate: Date {
        Date(timeIntervalSince1970: TimeInterval(connectedAt))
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

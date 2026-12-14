public enum FreepassOrPairingOutcome: Equatable {
    case freepassRedeemed(connectAfter: Bool)
    case pairingSignedIn(connectAfter: Bool)
    case cancelled

    public var isCancelled: Bool {
        self == .cancelled
    }

    public var isPairingSignedIn: Bool {
        if case .pairingSignedIn = self {
            return true
        }
        return false
    }

    public var connectAfter: Bool {
        switch self {
        case let .freepassRedeemed(connectAfter), let .pairingSignedIn(connectAfter):
            connectAfter
        case .cancelled:
            false
        }
    }
}

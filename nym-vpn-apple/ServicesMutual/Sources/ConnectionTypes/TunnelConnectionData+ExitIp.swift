import Foundation
import NymVPNLib

public extension TunnelConnectionData {
    /// The exit gateway's public address.
    var exitIp: String? {
        let ip: String
        switch self {
        case let .wireguard(data):
            ip = Self.host(of: data.exit.endpoint)
        case let .mixnet(data):
            ip = data.exitIp
        }
        let trimmed = ip.trimmingCharacters(in: .whitespaces)
        return trimmed.isEmpty ? nil : trimmed
    }

    /// "1.2.3.4:51820" -> "1.2.3.4", "[2001:db8::1]:51820" -> "2001:db8::1"
    static func host(of endpoint: String) -> String {
        if endpoint.hasPrefix("["), let end = endpoint.firstIndex(of: "]") {
            return String(endpoint[endpoint.index(after: endpoint.startIndex)..<end])
        }
        if endpoint.filter({ $0 == ":" }).count == 1, let colon = endpoint.firstIndex(of: ":") {
            return String(endpoint[..<colon])
        }
        return endpoint
    }
}

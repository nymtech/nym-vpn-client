import Foundation

/// A server target the user excluded from gateway selection, persisted by core in `excluded.json`.
/// Mirrors `nym_vpn_lib_types::GatewaySelector`. Unlike favorites, one list covers both entry and exit.
public enum ServerExclusion: Codable, Hashable, Sendable {
    case gateway(String)
    case country(String)
    case region(String)
}

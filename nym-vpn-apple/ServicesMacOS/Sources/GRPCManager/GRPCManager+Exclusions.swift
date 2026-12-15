import NymVPNLib

// `NymVPNLib.Selector` is spelled out: a bare `Selector` is ambiguous with `ObjectiveC.Selector`.
extension GRPCManager {
    /// Gateways, countries and regions the daemon never selects.
    public func excludedSelectors() async throws -> [NymVPNLib.Selector] {
        try await client.getExcludedSelectors().excluded
    }

    public func addExcludedSelector(_ selector: NymVPNLib.Selector) async throws {
        try await client.addExcludedSelector(selector: selector)
    }

    public func removeExcludedSelector(_ selector: NymVPNLib.Selector) async throws {
        try await client.removeExcludedSelector(selector: selector)
    }
}

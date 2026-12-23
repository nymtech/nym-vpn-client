import NymVPNLib

extension GRPCManager {
    /// Gateways, countries and regions the daemon never selects.
    public func excludedGatewaySelectors() async throws -> [NymVPNLib.GatewaySelector] {
        try await client.getExcludedGatewaySelectors().excluded
    }

    public func addExcludedGatewaySelector(_ selector: NymVPNLib.GatewaySelector) async throws {
        try await client.addExcludedGatewaySelector(selector: selector)
    }

    public func removeExcludedGatewaySelector(_ selector: NymVPNLib.GatewaySelector) async throws {
        try await client.removeExcludedGatewaySelector(selector: selector)
    }
}

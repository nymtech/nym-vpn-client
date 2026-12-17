import NymVPNLib

extension GRPCManager {
    public func setSentryEnabled(_ isEnabled: Bool) async throws {
        if isEnabled {
            try await client.enableSentry()
        } else {
            try await client.disableSentry()
        }
        isSentryEnabled = isEnabled
    }

    public func setNetworkStatisticsEnabled(_ isEnabled: Bool) async throws {
        try await client.networkStatsSetEnabled(enabled: isEnabled)
    }

    public func isNetworkStatisticsEnabled() async throws -> Bool {
        try await client.getConfig().networkStats.enabled
    }

    public func needFullDiskAccess() async throws -> Bool {
        try await client.needFullDiskPermissions()
    }

    public func runDiagnostic() async throws -> String? {
        try await client.runDiagnostic()
    }
}

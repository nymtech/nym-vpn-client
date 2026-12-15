import Foundation
import ConnectionTypes
import PathManager
import NymVPNLib

// Exclusions are core state: the vpn service applies them when it selects gateways.
// On macOS the daemon owns them, so every call goes through it.
// On iOS the vpn service runs in the tunnel extension, so the app edits the file the service loads
// (`excluded.json` in the per-network folder). An edit applies from the next start of the tunnel.
extension GatewayWorker {
    func fetchExclusions() async throws -> [ServerExclusion] {
#if os(iOS)
        let dataDir = try await exclusionsDataDir()
        let selectors = await getExclusionsNoService(dataDir: dataDir).excluded
#elseif os(macOS)
        let selectors = try await grpcManager.excludedSelectors()
#endif
        return selectors.map { ServerExclusion(selector: $0) }
    }

    func setExcluded(_ exclusion: ServerExclusion, isExcluded: Bool) async throws {
#if os(iOS)
        let dataDir = try await exclusionsDataDir()
        if isExcluded {
            try await addExclusionNoService(dataDir: dataDir, selector: exclusion.selector)
        } else {
            try await removeExclusionNoService(dataDir: dataDir, selector: exclusion.selector)
        }
#elseif os(macOS)
        if isExcluded {
            try await grpcManager.addExcludedSelector(exclusion.selector)
        } else {
            try await grpcManager.removeExcludedSelector(exclusion.selector)
        }
#endif
    }

#if os(iOS)
    /// Core keeps exclusions in `network_data_dir` = `data_dir.join(network_name)`, like recents.
    private func exclusionsDataDir() async throws -> String {
        let networkName = await configurationManager.currentEnvString
        return try PathManager.dataFolderURL().appendingPathComponent(networkName).path()
    }
#endif
}

// `NymVPNLib.Selector` is spelled out: a bare `Selector` is ambiguous with `ObjectiveC.Selector`.
private extension ServerExclusion {
    var selector: NymVPNLib.Selector {
        switch self {
        case let .gateway(identity):
            .gateway(identity: identity)
        case let .country(countryCode):
            .country(twoLetterIsoCountryCode: countryCode)
        case let .region(region):
            .region(region: region)
        }
    }

    init(selector: NymVPNLib.Selector) {
        switch selector {
        case let .gateway(identity):
            self = .gateway(identity)
        case let .country(twoLetterIsoCountryCode):
            self = .country(twoLetterIsoCountryCode)
        case let .region(region):
            self = .region(region)
        }
    }
}

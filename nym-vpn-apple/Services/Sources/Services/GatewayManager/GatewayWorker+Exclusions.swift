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
        let selectors = try await exclusionsController().getExclusions().excluded
#elseif os(macOS)
        let selectors = try await grpcManager.excludedGatewaySelectors()
#endif
        return selectors.map { ServerExclusion(selector: $0) }
    }

    func setExcluded(_ exclusion: ServerExclusion, isExcluded: Bool) async throws {
#if os(iOS)
        let controller = try await exclusionsController()
        if isExcluded {
            try await controller.addExclusion(selector: exclusion.selector)
        } else {
            try await controller.removeExclusion(selector: exclusion.selector)
        }
#elseif os(macOS)
        if isExcluded {
            try await grpcManager.addExcludedGatewaySelector(exclusion.selector)
        } else {
            try await grpcManager.removeExcludedGatewaySelector(exclusion.selector)
        }
#endif
    }

#if os(iOS)
    /// Built per call, like the favorites controller: it caches the file contents at init, and
    /// the folder changes with the environment.
    /// Core keeps exclusions in `network_data_dir` = `data_dir.join(network_name)`, like recents,
    /// so unlike favorites the network component is required here.
    private func exclusionsController() async throws -> ExclusionsController {
        let networkName = await configurationManager.currentEnvString
        let networkDataDir = try PathManager.dataFolderURL()
            .appendingPathComponent(networkName)
            .path(percentEncoded: false)
        return await ExclusionsController.open(networkDataDir: networkDataDir)
    }
#endif
}

private extension ServerExclusion {
    var selector: NymVPNLib.GatewaySelector {
        switch self {
        case let .gateway(identity):
            .gateway(identity: identity)
        case let .country(countryCode):
            .country(twoLetterIsoCountryCode: countryCode)
        case let .region(region):
            .region(region: region)
        }
    }

    init(selector: NymVPNLib.GatewaySelector) {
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

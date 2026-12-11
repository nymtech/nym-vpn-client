import Combine
import Foundation
import AppSettings
import ConnectionManager
import ConnectionTypes
#if os(macOS)
import AppKit
#endif

/// The home pills, rebuilt whenever a setting behind them changes.
@Observable
@MainActor final class HomePillsViewModel {
    private(set) var pills: [HomePill] = []

    @ObservationIgnored private let appSettings: AppSettings
    @ObservationIgnored private let connectionManager: ConnectionManager
    @ObservationIgnored private var cancellables = Set<AnyCancellable>()
    @ObservationIgnored private var refreshTask: Task<Void, Never>?

    init(appSettings: AppSettings, connectionManager: ConnectionManager) {
        self.appSettings = appSettings
        self.connectionManager = connectionManager
        refresh()
        observe()
    }
}

private extension HomePillsViewModel {
    func observe() {
        // @Published fires before the value is set, so read it on the next main-queue turn
        let changes: [AnyPublisher<Void, Never>] = [
            connectionManager.$connectionType.map { _ in () }.eraseToAnyPublisher(),
            connectionManager.$connectionConfig.map { _ in () }.eraseToAnyPublisher(),
            appSettings.$bridgeModePublisher.map { _ in () }.eraseToAnyPublisher(),
            appSettings.$transportPreferencePublisher.map { _ in () }.eraseToAnyPublisher(),
            appSettings.$isCustomDnsEnabledPublisher.map { _ in () }.eraseToAnyPublisher(),
            appSettings.$customDnsPublisher.map { _ in () }.eraseToAnyPublisher()
        ]
        Publishers.MergeMany(changes)
            .receive(on: DispatchQueue.main)
            .sink { [weak self] in self?.refresh() }
            .store(in: &cancellables)
#if os(macOS)
        // recount on return to the app, to drop uninstalled apps
        NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)
            .receive(on: DispatchQueue.main)
            .sink { [weak self] _ in self?.refresh() }
            .store(in: &cancellables)
#endif
    }

    func refresh() {
        let config = connectionManager.connectionConfig
        let inputs = HomePill.Inputs(
            isTwoHop: connectionManager.connectionType == .wireguard,
            bridgeMode: appSettings.bridgeMode,
            transport: appSettings.transportPreference,
            mixnetTuning: config.mixnetTuningConfig,
            geoExclusion: config.geoExclusionConfig,
            // an empty list falls back to the default DNS
            isCustomDnsEnabled: appSettings.isCustomDnsEnabled && !appSettings.customDns.isEmpty
        )
        refreshTask?.cancel()
        refreshTask = Task { [weak self] in
            // off the main actor: an app on a sleeping disk or a share can be slow to check
            var withApps = inputs
            withApps.bypassedApps = await Self.bypassedApps(config.splitTunnelConfig)
            guard !Task.isCancelled, let self else { return }
            let pills = HomePill.pills(for: withApps)
            if pills != self.pills {
                self.pills = pills
            }
        }
    }

    /// Excluded apps that are still installed.
    nonisolated static func bypassedApps(_ config: SplitTunnelConfig) async -> Int {
        guard config.isEnabled else {
            return 0
        }
        return config.appPaths.filter { FileManager.default.fileExists(atPath: $0) }.count
    }
}

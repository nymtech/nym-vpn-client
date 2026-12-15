import Combine
import Foundation
import Network
import NetworkExtension
import ConnectionManager
import TunnelStatus
import Logging

@MainActor public final class NetworkMonitor {
#if os(iOS)
    private var pathMonitor: NWPathMonitor?
    private var isPathSatisfied: Bool?
#endif

    private var tunnelStatus: TunnelStatus?
    private var tunnelStatusSink: AnyCancellable?

    private let logger = Logger(label: "NetworkMonitor")

    @Published public private(set) var isNetworkReachable = true

    public static let shared = NetworkMonitor(connectionManager: .shared)

    init(connectionManager: ConnectionManager) {
        tunnelStatusSink = connectionManager.$currentTunnelStatus
            .removeDuplicates()
            .sink { [weak self] status in
                self?.handleTunnelStatusUpdate(status)
            }
    }

    private func handleTunnelStatusUpdate(_ status: TunnelStatus) {
        tunnelStatus = status
#if os(iOS)
        updatePathMonitor(for: status)
#endif
        reconcile()
    }

    private func reconcile() {
        guard let tunnelStatus else { return }

        switch tunnelStatus {
        case .disconnected:
#if os(iOS)
            if let isPathSatisfied {
                update(isNetworkReachable: isPathSatisfied)
            }
#else
            update(isNetworkReachable: true)
#endif

        case .connected, .connecting, .disconnecting(.reconnect), .error:
            update(isNetworkReachable: true)

        case .offline:
            update(isNetworkReachable: false)

        case .disconnecting(.nothing), .disconnecting(.offline), .disconnecting(.error), .unknown:
            break
        }
    }

    private func update(isNetworkReachable: Bool) {
        if self.isNetworkReachable != isNetworkReachable {
            self.isNetworkReachable = isNetworkReachable
        }
    }
}

#if os(iOS)
extension NetworkMonitor {
    private func updatePathMonitor(for status: TunnelStatus) {
        // Network extension isn't running when disconnected, so the path monitor fills in
        switch status {
        case .disconnected:
            startPathMonitor()

        case .connecting, .connected, .disconnecting, .error, .offline, .unknown:
            stopPathMonitor()
        }
    }

    private func startPathMonitor() {
        guard pathMonitor == nil else { return }

        logger.info("Start path monitor")

        let pathMonitor = NWPathMonitor()
        pathMonitor.pathUpdateHandler = { [weak self] path in
            MainActor.assumeIsolated {
                self?.handlePathUpdate(path)
            }
        }
        pathMonitor.start(queue: .main)
        self.pathMonitor = pathMonitor
    }

    private func stopPathMonitor() {
        if let pathMonitor {
            logger.info("Stop path monitor")

            pathMonitor.cancel()
            self.pathMonitor = nil
        }
        isPathSatisfied = nil
    }

    private func handlePathUpdate(_ path: Network.NWPath) {
        let isSatisfied = path.status == .satisfied || path.status == .requiresConnection
        logger.info("Path changed: \(isSatisfied ? "satisfied" : "unsatisfied")")
        isPathSatisfied = isSatisfied
        reconcile()
    }
}
#endif

import XCTest
@testable import Home
import AppSettings
import ConnectionManager
import CredentialsManager
import GatewayManager
import ImpactGenerator
import NetworkMonitor
import SnackbarManager
import TunnelStatus

@MainActor
final class HomeExitIpAndPillNavigationTests: XCTestCase {
    func testExitIpShowsOnlyWhileConnected() {
        let viewModel = ConnectionStatusViewModel(connectionManager: .shared)
        viewModel.exitIp = "203.0.113.42"
        let others: [TunnelStatus] = [
            .connecting(nil), .disconnected, .disconnecting(.nothing), .disconnecting(.reconnect),
            .error(.tunnelProvider), .offline(reconnect: false), .offline(reconnect: true), .unknown
        ]
        for status in others {
            viewModel.status = status
            XCTAssertNil(viewModel.connectedExitIp, "\(status)")
        }
        viewModel.status = .connected(nil)
        XCTAssertEqual(viewModel.connectedExitIp, "203.0.113.42")
    }

    func testPillOpensSettingsThenItsPageOnce() {
        let viewModel = makeViewModel()
        viewModel.openPill(.dns)
        XCTAssertEqual(viewModel.path.count, 2)
        XCTAssertEqual(viewModel.settingsHighlight, .dns)

        // a second tap while Settings is open does nothing
        viewModel.openPill(.tuning)
        XCTAssertEqual(viewModel.path.count, 2)
        XCTAssertEqual(viewModel.settingsHighlight, .dns)
    }

    func testHighlightClearsBackOnHome() {
        let viewModel = makeViewModel()
        viewModel.openPill(.dns)
        viewModel.path.removeLast(viewModel.path.count)
        XCTAssertNil(viewModel.settingsHighlight)
    }

    private func makeViewModel() -> AppFeatureViewModel {
#if os(iOS)
        AppFeatureViewModel(
            appSettings: .shared,
            credentialsManager: .shared,
            connectionManager: .shared,
            gatewayManager: .shared,
            snackbarManager: .shared,
            impactGenerator: .shared,
            networkMonitor: .shared
        )
#elseif os(macOS)
        AppFeatureViewModel(
            appSettings: .shared,
            credentialsManager: .shared,
            connectionManager: .shared,
            gatewayManager: .shared,
            snackbarManager: .shared,
            impactGenerator: .shared,
            networkMonitor: .shared,
            grpcManager: .shared
        )
#endif
    }
}

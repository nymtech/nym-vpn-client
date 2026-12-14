import XCTest
import ErrorReason
@testable import Home
import AppSettings
import ConnectionManager
import ConnectionTypes
import CredentialsManager
import GatewayManager
import ImpactGenerator
import NetworkMonitor
import SnackbarManager
import TunnelStatus
import UIComponents

@MainActor
final class OneClickViewModelGatewayIndependenceTests: XCTestCase {
    private var savedLastError: Error?
    private var savedTunnelStatus: TunnelStatus = .unknown

    override func setUp() {
        super.setUp()
        savedLastError = ConnectionManager.shared.lastError
        savedTunnelStatus = ConnectionManager.shared.currentTunnelStatus
    }

    override func tearDown() {
        ConnectionManager.shared.lastError = savedLastError
        ConnectionManager.shared.currentTunnelStatus = savedTunnelStatus
        super.tearDown()
    }

#if os(iOS)
    private func makeViewModel() -> OneClickViewModel {
        OneClickViewModel(
            appSettings: .shared,
            connectionManager: .shared,
            credentialsManager: .shared,
            gatewayManager: .shared,
            snackbarManager: .shared,
            impactGenerator: .shared,
            networkMonitor: .shared
        )
    }
#elseif os(macOS)
    private func makeViewModel() -> OneClickViewModel {
        OneClickViewModel(
            appSettings: .shared,
            connectionManager: .shared,
            credentialsManager: .shared,
            gatewayManager: .shared,
            snackbarManager: .shared,
            impactGenerator: .shared,
            networkMonitor: .shared,
            grpcManager: .shared
        )
    }
#endif

    // Consent is surfaced by the family-warning modal, not the connect button.
    // The drawer button must stay `.stop` so it is not a second consent surface.
    func testIndependenceErrorMapsToStopConnectState() async {
        let viewModel = makeViewModel()
        ConnectionManager.shared.currentTunnelStatus = .error(.tunnelProvider)
        ConnectionManager.shared.lastError = ErrorReason(.needsRelaxedIndependenceCriteria)
        await Task.yield()
        XCTAssertEqual(viewModel.connectState, .stop)
    }

    func testConnectingTunnelStatusMapsToConnectingConnectState() async {
        let viewModel = makeViewModel()
        ConnectionManager.shared.currentTunnelStatus = .connecting(nil)
        ConnectionManager.shared.lastError = nil
        await Task.yield()
        XCTAssertEqual(viewModel.connectState, .connecting)
    }

    func testConnectedTunnelStatusMapsToConnectedConnectState() async {
        let viewModel = makeViewModel()
        ConnectionManager.shared.currentTunnelStatus = .connected(nil)
        ConnectionManager.shared.lastError = nil
        await Task.yield()
        XCTAssertEqual(viewModel.connectState, .connected)
    }

    func testDisconnectFromErrorDoesNotConnectWhenAlreadyDisconnected() async {
        let viewModel = makeViewModel()
        ConnectionManager.shared.currentTunnelStatus = .disconnected
        ConnectionManager.shared.lastError = nil
        viewModel.disconnectFromError()
        await Task.yield()
        XCTAssertNotEqual(viewModel.connectState, .connecting)
    }

    // The consent error is still preserved (so the arc shows the consent state
    // and the modal stays actionable), but the connect button stays `.stop`.
    func testIndependenceConsentIsPreservedButButtonStaysStop() async {
        let viewModel = makeViewModel()
        ConnectionManager.shared.currentTunnelStatus = .error(.tunnelProvider)
        ConnectionManager.shared.lastError = ErrorReason(.needsRelaxedIndependenceCriteria)
        await Task.yield()
        XCTAssertTrue(
            GatewayIndependenceArcPolicy.shouldPreserveIndependenceConsentError(
                status: .error(.tunnelProvider),
                lastError: ErrorReason(.needsRelaxedIndependenceCriteria)
            )
        )
        XCTAssertEqual(viewModel.connectState, .stop)
    }

    func testPinnedNodeMissingInTargetModeBlocksSwitch() {
        let viewModel = makeViewModel()
        let manager = ConnectionManager.shared
        let savedConfig = manager.connectionConfig
        let savedExit = GatewayManager.shared.exit
        let savedVpn = GatewayManager.shared.vpn
        defer {
            manager.connectionConfig = savedConfig
            GatewayManager.shared.exit = savedExit
            GatewayManager.shared.vpn = savedVpn
        }
        func node(_ id: String) -> GatewayNode {
            GatewayNode(
                id: id,
                location: nil,
                performance: nil,
                mixnetScore: .noScore,
                name: nil,
                description: nil,
                buildVersion: nil,
                ipv4s: [],
                ipv6s: [],
                bridges: nil
            )
        }
        GatewayManager.shared.exit = [node("mixnet-only")]
        GatewayManager.shared.vpn = [node("dvpn-only")]
        manager.connectionConfig.entry = .random
        manager.connectionConfig.exit = .gateway("dvpn-only")
        XCTAssertFalse(viewModel.arePinnedNodesAvailable(in: .anonymous))
        XCTAssertTrue(viewModel.arePinnedNodesAvailable(in: .fast))
        GatewayManager.shared.exit = []
        XCTAssertTrue(viewModel.arePinnedNodesAvailable(in: .anonymous))
        manager.connectionConfig.exit = .auto
        XCTAssertTrue(viewModel.arePinnedNodesAvailable(in: .anonymous))
    }
}

import XCTest
import ErrorReason
@testable import Home
import ConnectionManager
import TunnelStatus
import UIComponents

@MainActor
final class ConnectionStatusViewModelTests: XCTestCase {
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

    private func makeViewModel() -> ConnectionStatusViewModel {
        ConnectionStatusViewModel(connectionManager: .shared)
    }

    func testConnectingRouteKeyOnlyWhileConnecting() {
        let viewModel = makeViewModel()
        viewModel.connectingRoute = .front
        viewModel.status = .connecting(nil)
        XCTAssertEqual(viewModel.connectingRouteKey, "connectingRoute.front")
        viewModel.status = .connected(nil)
        XCTAssertNil(viewModel.connectingRouteKey)
        viewModel.status = .connecting(nil)
        viewModel.connectingRoute = nil
        XCTAssertNil(viewModel.connectingRouteKey)
    }

    func testLandedRouteKeyOnlyWhenFailoverRouteEndsWhileConnecting() {
        let viewModel = makeViewModel()
        let manager = ConnectionManager.shared
        let setStatus = { (status: TunnelStatus) in
            manager.currentTunnelStatus = status
            RunLoop.main.run(until: Date().addingTimeInterval(0.05))
        }
        setStatus(.connecting(nil))
        viewModel.apply(route: nil)
        XCTAssertNil(viewModel.connectingRouteKey)
        viewModel.apply(route: .front)
        viewModel.apply(route: .direct)
        XCTAssertEqual(viewModel.connectingRouteKey, "connectingRoute.front")
        viewModel.apply(route: .relay)
        viewModel.apply(route: nil)
        XCTAssertEqual(viewModel.connectingRouteKey, "connectingRoute.landed")
        setStatus(.disconnecting(.nothing))
        setStatus(.connecting(nil))
        XCTAssertNil(viewModel.connectingRouteKey)
        viewModel.apply(route: .front)
        setStatus(.disconnecting(.nothing))
        setStatus(.connecting(nil))
        viewModel.apply(route: nil)
        XCTAssertNil(viewModel.connectingRouteKey)
    }

    func testRouteStepsForwardOnlyAndResetsOnNewConnect() {
        let viewModel = makeViewModel()
        viewModel.apply(status: .connecting(nil))
        viewModel.apply(route: .front)
        viewModel.apply(route: .relay)
        viewModel.apply(route: .front)
        XCTAssertEqual(viewModel.connectingRouteKey, "connectingRoute.relay")
        viewModel.apply(status: .disconnecting(.nothing))
        viewModel.apply(status: .connecting(nil))
        viewModel.apply(route: .front)
        XCTAssertEqual(viewModel.connectingRouteKey, "connectingRoute.front")
    }

    func testFailoverRouteThenConnectedLandsInConnected() {
        let viewModel = makeViewModel()
        viewModel.apply(status: .connecting(nil))
        viewModel.apply(route: .direct)
        viewModel.apply(status: .connected(nil))
        XCTAssertNil(viewModel.connectingRouteKey)
        viewModel.apply(status: .disconnecting(.nothing))
        viewModel.apply(status: .connecting(nil))
        viewModel.apply(route: .relay)
        viewModel.apply(status: .connected(nil))
        XCTAssertEqual(viewModel.connectingRouteKey, "connectingRoute.landed")
        viewModel.apply(status: .disconnecting(.nothing))
        XCTAssertNil(viewModel.connectingRouteKey)
    }

    func testRouteAtFinalTunnelStepIsIgnoredAndDoesNotLand() {
        let viewModel = makeViewModel()
        viewModel.mode = .anonymous
        viewModel.apply(status: .connecting(nil))
        viewModel.lastConnectingStep = .connectingTunnel
        viewModel.apply(route: .front)
        XCTAssertNil(viewModel.connectingRouteKey)
        viewModel.apply(status: .connected(nil))
        XCTAssertNil(viewModel.connectingRouteKey)
        viewModel.apply(status: .disconnecting(.nothing))
        viewModel.apply(status: .connecting(nil))
        viewModel.lastConnectingStep = .selectingGateways
        viewModel.apply(route: .front)
        viewModel.lastConnectingStep = .connectingTunnel
        viewModel.apply(route: .relay)
        XCTAssertEqual(viewModel.connectingRouteKey, "connectingRoute.front")
        viewModel.apply(status: .connected(nil))
        XCTAssertEqual(viewModel.connectingRouteKey, "connectingRoute.landed")
    }

    func testRouteAtRegistrationStepFollowsTunnelMode() {
        let viewModel = makeViewModel()
        viewModel.mode = .fast
        viewModel.apply(status: .connecting(nil))
        viewModel.lastConnectingStep = .registeringWithGateways
        viewModel.apply(route: .front)
        XCTAssertNil(viewModel.connectingRouteKey)
        viewModel.apply(status: .connected(nil))
        XCTAssertNil(viewModel.connectingRouteKey)
        viewModel.apply(status: .disconnecting(.nothing))
        viewModel.mode = .anonymous
        viewModel.apply(status: .connecting(nil))
        viewModel.lastConnectingStep = .registeringWithGateways
        viewModel.apply(route: .front)
        XCTAssertEqual(viewModel.connectingRouteKey, "connectingRoute.front")
        viewModel.apply(status: .connected(nil))
        XCTAssertEqual(viewModel.connectingRouteKey, "connectingRoute.landed")
    }

    func testRepeatedRouteIsJudgedOnlyOnceAtItsFirstStep() {
        let viewModel = makeViewModel()
        viewModel.mode = .fast
        viewModel.apply(status: .connecting(nil))
        viewModel.lastConnectingStep = .registeringWithGateways
        viewModel.apply(route: .front)
        viewModel.lastConnectingStep = .resolvingApiAddresses
        viewModel.apply(route: .front)
        XCTAssertNil(viewModel.connectingRouteKey)
        viewModel.apply(route: .relay)
        XCTAssertEqual(viewModel.connectingRouteKey, "connectingRoute.relay")
    }

    func testIndependenceErrorUsesAwaitingGatewayConsentArc() {
        let viewModel = makeViewModel()
        viewModel.status = .error(.tunnelProvider)
        viewModel.lastDisplayedStep = .establishingConnection
        ConnectionManager.shared.lastError = ErrorReason(.needsRelaxedIndependenceCriteria)

        XCTAssertEqual(viewModel.arcProgressState, .awaitingGatewayConsent(.establishingConnection))
    }

    func testIndependenceErrorDoesNotUseEstablishingConnectionStepArc() {
        let viewModel = makeViewModel()
        viewModel.status = .error(.tunnelProvider)
        viewModel.lastDisplayedStep = .establishingConnection
        ConnectionManager.shared.lastError = ErrorReason(.needsRelaxedIndependenceCriteria)

        if case .step(.establishingConnection) = viewModel.arcProgressState {
            XCTFail("Independence error must not present establishingConnection arc step")
        }
    }

    func testResumeKeepsReachedStepSoArcDoesNotUnload() {
        // macOS reaches the middle ring before the independence error; the
        // resumed connect must keep that step so rings don't unload.
        XCTAssertEqual(
            ConnectionStatusViewModel.resumedDisplayedStep(current: .choosingBestServers),
            .choosingBestServers
        )
    }

    func testResumeWithNoReachedStepFallsBackToOuterRing() {
        // iOS pre-flight errors before any step is reported; fall back to the
        // outer ring so the consent visual still shows a filled first ring.
        XCTAssertEqual(
            ConnectionStatusViewModel.resumedDisplayedStep(current: nil),
            .authenticatingAccount
        )
    }

    func testClearingIndependenceErrorRemovesAwaitingGatewayConsentArc() {
        let viewModel = makeViewModel()
        viewModel.status = .error(.tunnelProvider)
        ConnectionManager.shared.lastError = ErrorReason(.needsRelaxedIndependenceCriteria)
        guard case .awaitingGatewayConsent = viewModel.arcProgressState else {
            return XCTFail("Independence error must use the awaitingGatewayConsent arc")
        }

        ConnectionManager.shared.lastError = nil
        if case .awaitingGatewayConsent = viewModel.arcProgressState {
            XCTFail("Cleared independence error must not keep awaitingGatewayConsent arc")
        }
    }

    func testOfflineMidSessionIsBlocked() {
        let viewModel = makeViewModel()
        viewModel.status = .offline(reconnect: true)
        viewModel.isOnline = false

        XCTAssertEqual(viewModel.arcProgressState, .blocked)
    }

    func testOfflineWithNoSessionIsOffline() {
        let viewModel = makeViewModel()
        viewModel.status = .offline(reconnect: false)
        viewModel.isOnline = false

        XCTAssertEqual(viewModel.arcProgressState, .offline)
    }

    func testErrorWhileOfflineStillReadsAsError() {
        let viewModel = makeViewModel()
        viewModel.status = .error(.tunnelProvider)
        viewModel.isOnline = false
        ConnectionManager.shared.lastError = nil

        XCTAssertEqual(viewModel.arcProgressState, .failed)
    }

    func testConnectedWhileNetworkDropsKeepsTunnelState() {
        let viewModel = makeViewModel()
        viewModel.status = .connected(nil)
        viewModel.isOnline = false

        XCTAssertEqual(viewModel.arcProgressState, .connected(nil))
    }

    func testCancelingHoldsTheLastDisplayedStep() {
        let viewModel = makeViewModel()
        viewModel.status = .disconnecting(.nothing)
        viewModel.lastDisplayedStep = .choosingBestServers

        XCTAssertEqual(viewModel.arcProgressState, .canceling(.choosingBestServers))
    }

    func testIndependenceErrorWithNoReachedStepHoldsTheOuterRing() {
        let viewModel = makeViewModel()
        viewModel.status = .error(.tunnelProvider)
        viewModel.lastDisplayedStep = nil
        ConnectionManager.shared.lastError = ErrorReason(.needsRelaxedIndependenceCriteria)

        XCTAssertEqual(viewModel.arcProgressState, .awaitingGatewayConsent(.authenticatingAccount))
    }

    func testOfflineMidSessionIsBlockedEvenWhileTheNetworkReadsOnline() {
        let viewModel = makeViewModel()
        viewModel.status = .offline(reconnect: true)
        viewModel.isOnline = true

        XCTAssertEqual(viewModel.arcProgressState, .blocked)
    }
}

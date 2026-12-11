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

        XCTAssertEqual(viewModel.arcProgressState, .connected)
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

import XCTest
@testable import Home
import AppSettings
import ConnectionManager
import CredentialsManager
import GatewayManager
import ImpactGenerator
import NetworkMonitor
import SnackbarManager

@MainActor
final class AppFeatureViewModelConnectWhenReadyTests: XCTestCase {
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

    private func makeViewModelInLoginProcessing() -> AppFeatureViewModel {
        let viewModel = makeViewModel()
        viewModel.handleSessionEvent(.authCompleted(outcome: .loginReady, flow: .login))
        XCTAssertEqual(viewModel.drawerContent, .processing)
        return viewModel
    }

    func testWaitsWhileLoginProcessing() {
        let viewModel = makeViewModelInLoginProcessing()

        viewModel.handleSessionEvent(.connectWhenReady)

        XCTAssertTrue(viewModel.isConnectPending)
    }

    func testDroppedWhenProcessingFails() {
        let viewModel = makeViewModelInLoginProcessing()
        viewModel.handleSessionEvent(.connectWhenReady)

        viewModel.handleSessionEvent(.processingFailed(.cancelled))

        XCTAssertFalse(viewModel.isConnectPending)
    }

    func testDroppedWhenRoutedToPlanPurchase() {
        let viewModel = makeViewModelInLoginProcessing()
        viewModel.handleSessionEvent(.connectWhenReady)

        viewModel.handleSessionEvent(.requestPlanPurchase)

        XCTAssertFalse(viewModel.isConnectPending)
    }

    func testDroppedWhenCredentialRemoved() {
        let viewModel = makeViewModelInLoginProcessing()
        viewModel.handleSessionEvent(.connectWhenReady)

        viewModel.handleSessionEvent(.credentialRemoved)

        XCTAssertFalse(viewModel.isConnectPending)
    }

    func testIgnoredOnWelcome() {
        let viewModel = makeViewModel()
        viewModel.drawerContent = .welcome
        viewModel.pendingDrawerContent = nil

        viewModel.handleSessionEvent(.connectWhenReady)

        XCTAssertFalse(viewModel.isConnectPending)
    }
}

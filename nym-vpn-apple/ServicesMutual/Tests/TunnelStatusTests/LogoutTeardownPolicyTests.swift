import Testing
import TunnelStatus

struct LogoutTeardownPolicyTests {
    @Test func disconnectedSkipsDisconnectWait() {
        #expect(!LogoutTeardownPolicy.needsDisconnectWait(for: .disconnected))
    }

    @Test func disconnectingWaitsWithoutSecondDisconnect() {
        #expect(LogoutTeardownPolicy.needsDisconnectWait(for: .disconnecting(.nothing)))
    }

    @Test func connectedInitiatesDisconnectAndWaits() {
        #expect(LogoutTeardownPolicy.needsDisconnectWait(for: .connected(nil)))
    }

    @Test func offlineInitiatesDisconnectAndWaits() {
        #expect(LogoutTeardownPolicy.needsDisconnectWait(for: .offline(reconnect: false)))
    }

    @Test func disconnectWaitCapMatchesRustDisconnectBudget() {
        #expect(LogoutTeardownPolicy.disconnectWaitCapSeconds == 7)
    }

    @Test func profileResetRequiresDisconnectWithinCap() {
        #expect(LogoutTeardownPolicy.shouldResetVpnProfileAfterLogoutDisconnect(disconnectedInTime: true))
        #expect(!LogoutTeardownPolicy.shouldResetVpnProfileAfterLogoutDisconnect(disconnectedInTime: false))
    }
}

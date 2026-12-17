import XCTest
import ConnectionManager
@testable import Settings

@MainActor
final class SettingsToggleBindingTests: XCTestCase {
    func testSetAdBlockingUpdatesVpnSettings() {
        let settings = ConnectionManager.shared.vpnSettings
        let prior = settings.isAdBlockerEnabled
        defer { ConnectionManager.shared.setAdBlocking(prior) }

        ConnectionManager.shared.setAdBlocking(true)
        XCTAssertTrue(settings.isAdBlockerEnabled)

        ConnectionManager.shared.setAdBlocking(false)
        XCTAssertFalse(settings.isAdBlockerEnabled)
    }

    func testSetLanBypassUpdatesVpnSettings() {
        let settings = ConnectionManager.shared.vpnSettings
        let prior = settings.isLanBypassEnabled
        defer { ConnectionManager.shared.setLanBypassEnabled(prior) }

        ConnectionManager.shared.setLanBypassEnabled(true)
        XCTAssertTrue(settings.isLanBypassEnabled)

        ConnectionManager.shared.setLanBypassEnabled(false)
        XCTAssertFalse(settings.isLanBypassEnabled)
    }

    func testSetTransportPreferenceUpdatesVpnSettings() {
        let settings = ConnectionManager.shared.vpnSettings
        let prior = settings.transportPreference
        defer { ConnectionManager.shared.setTransportPreference(prior) }

        ConnectionManager.shared.setTransportPreference(.quic)
        XCTAssertEqual(settings.transportPreference, .quic)

        ConnectionManager.shared.setTransportPreference(.auto)
        XCTAssertEqual(settings.transportPreference, .auto)
    }
}

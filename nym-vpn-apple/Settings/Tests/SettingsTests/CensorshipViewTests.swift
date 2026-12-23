import XCTest
@testable import Settings

@MainActor
final class CensorshipViewTests: XCTestCase {
    func testPickerShowsWhileBridgesAreAlwaysOn() {
        XCTAssertTrue(CensorshipView.showsTransportPreference(mode: .on, transport: .auto))
        XCTAssertTrue(CensorshipView.showsTransportPreference(mode: .on, transport: .tls))
    }

    func testAutoHidesPickerUnlessATransportIsPinned() {
        XCTAssertFalse(CensorshipView.showsTransportPreference(mode: .auto, transport: .auto))
        XCTAssertTrue(CensorshipView.showsTransportPreference(mode: .auto, transport: .tls))
    }

    func testOffHidesPickerEvenWithAPin() {
        XCTAssertFalse(CensorshipView.showsTransportPreference(mode: .off, transport: .auto))
        XCTAssertFalse(CensorshipView.showsTransportPreference(mode: .off, transport: .tls))
    }
}

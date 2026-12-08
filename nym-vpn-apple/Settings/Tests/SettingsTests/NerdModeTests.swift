import XCTest
@testable import Settings

final class NerdModeTests: XCTestCase {
    func testSwitchAppearsOnlyForASearchForNerdWhileOff() {
        XCTAssertFalse(NerdMode.isListed(isOn: false, query: ""))
        XCTAssertFalse(NerdMode.isListed(isOn: false, query: "advanced"))
        XCTAssertFalse(NerdMode.isListed(isOn: false, query: "ne"))
        XCTAssertTrue(NerdMode.isListed(isOn: false, query: "Nerd"))
        XCTAssertTrue(NerdMode.isListed(isOn: false, query: " NERD mode "))
    }

    func testOnceOnTheSwitchStaysListedSoItCanBeTurnedOff() {
        XCTAssertTrue(NerdMode.isListed(isOn: true, query: ""))
        XCTAssertTrue(NerdMode.isListed(isOn: true, query: "dns"))
    }
}

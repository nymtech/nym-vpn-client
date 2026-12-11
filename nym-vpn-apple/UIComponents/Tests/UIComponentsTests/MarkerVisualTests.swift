import XCTest
@testable import UIComponents

final class MarkerVisualTests: XCTestCase {
    func testOrbitTurnsOnceOverThePeriod() {
        XCTAssertEqual(MarkerOrbit.angle(at: 0), 0, accuracy: 0.0001)
        XCTAssertEqual(MarkerOrbit.angle(at: 1), 90, accuracy: 0.0001)
        XCTAssertEqual(MarkerOrbit.angle(at: 2), 180, accuracy: 0.0001)
        for time in stride(from: 0.0, to: 8.0, by: 0.1) {
            let angle = MarkerOrbit.angle(at: time)
            XCTAssertGreaterThanOrEqual(angle, 0)
            XCTAssertLessThan(angle, 360)
        }
    }

    func testFaceIsStillWithoutElapsedTime() {
        XCTAssertEqual(MarkerFaceModel.dvpnFrame(elapsed: nil), MarkerFaceModel.DvpnFrame())
        XCTAssertEqual(MarkerFaceModel.mixFrame(elapsed: nil), MarkerFaceModel.MixFrame())
        XCTAssertTrue(MarkerFaceModel.mixPackets(elapsed: nil).isEmpty)
    }

    func testDvpnLoopIsTwelveLegsOverFourAndAHalfSeconds() {
        XCTAssertEqual(MarkerFaceModel.dvpnLegs.count, 12)
        XCTAssertEqual(MarkerFaceModel.dvpnLoop, 4.5, accuracy: 0.0001)
    }

    func testDvpnPacketSwellsTheNodeItRestsIn() {
        let start = MarkerFaceModel.dvpnFrame(elapsed: 0)
        XCTAssertNil(start.packet)
        XCTAssertEqual(start.swellNode, MarkerFaceModel.device)
        XCTAssertEqual(start.swell, 0, accuracy: 0.0001)
        // halfway through the first pause the device ring is at full swell
        XCTAssertEqual(MarkerFaceModel.dvpnFrame(elapsed: 0.175).swell, 1, accuracy: 0.0001)
    }

    func testDvpnGoesOutOverTheUpperLaneAndBackOverTheLower() throws {
        // legs: pause 0.35, hop 0.3, pause 0.35, tunnel 0.6 (1.0 to 1.6) ... tunnel back 3.25 to 3.85
        let out = try XCTUnwrap(MarkerFaceModel.dvpnFrame(elapsed: 1.3).packet)
        XCTAssertLessThan(out.y, MarkerFaceModel.midY)
        let back = try XCTUnwrap(MarkerFaceModel.dvpnFrame(elapsed: 3.55).packet)
        XCTAssertGreaterThan(back.y, MarkerFaceModel.midY)
        let hop = try XCTUnwrap(MarkerFaceModel.dvpnFrame(elapsed: 0.5).packet)
        XCTAssertGreaterThan(hop.x, MarkerFaceModel.device.x)
        XCTAssertLessThan(hop.x, MarkerFaceModel.entry.x)
    }

    func testDvpnLoops() {
        XCTAssertEqual(
            MarkerFaceModel.dvpnFrame(elapsed: 0.5).packet?.x ?? 0,
            MarkerFaceModel.dvpnFrame(elapsed: 5.0).packet?.x ?? 0,
            accuracy: 0.0001
        )
    }

    func testEasingStartsSlowAndEndsSlow() {
        XCTAssertEqual(MarkerFaceModel.fastOutSlowIn(0), 0)
        XCTAssertEqual(MarkerFaceModel.fastOutSlowIn(1), 1)
        XCTAssertGreaterThan(MarkerFaceModel.fastOutSlowIn(0.5), 0.5)
        XCTAssertLessThan(MarkerFaceModel.fastOutSlowIn(0.1), 0.1)
    }

    func testMixnetRouteChangesEachPeriodAndCrossfades() {
        XCTAssertEqual(MarkerFaceModel.mixFrame(elapsed: 0).route, 0)
        XCTAssertEqual(MarkerFaceModel.mixFrame(elapsed: 3.0).fade, 0, accuracy: 0.0001)
        let fading = MarkerFaceModel.mixFrame(elapsed: 3.225)
        XCTAssertEqual(fading.fade, 0.5, accuracy: 0.0001)
        XCTAssertEqual(fading.next, 1)
        XCTAssertEqual(MarkerFaceModel.mixFrame(elapsed: 3.46).route, 1)
        XCTAssertEqual(MarkerFaceModel.mixFrame(elapsed: 3.45 * 5 + 0.01).route, 0)
    }

    func testMixnetPacketsLeaveOppositeEndsAndSwapAtHalfCycle() throws {
        let start = MarkerFaceModel.mixPackets(elapsed: 0)
        XCTAssertEqual(start.map(\.center), [MarkerFaceModel.mixEntry, MarkerFaceModel.mixExit])
        let packets = MarkerFaceModel.mixPackets(elapsed: 1.5)
        XCTAssertEqual(packets.count, 8)
        try XCTSkipUnless(packets.count >= 2, "no packets to compare")
        // newest positions are last: at half a cycle each packet is at the far end
        let half = packets.suffix(2).map(\.center)
        XCTAssertEqual(half[0].x, MarkerFaceModel.mixExit.x, accuracy: 0.0001)
        XCTAssertEqual(half[1].x, MarkerFaceModel.mixEntry.x, accuracy: 0.0001)
    }

    func testMixnetHasNoPacketsDuringTheCrossfade() {
        XCTAssertTrue(MarkerFaceModel.mixPackets(elapsed: 3.2).isEmpty)
    }

    func testMixnetRoutesRunEntryThroughEachLayerToExit() {
        for route in MarkerFaceModel.mixRoutes {
            XCTAssertEqual(route.points.count, 5)
            XCTAssertEqual(route.points.first, MarkerFaceModel.mixEntry)
            XCTAssertEqual(route.points.last, MarkerFaceModel.mixExit)
            XCTAssertEqual(route.points.dropFirst().dropLast().map(\.x), MarkerFaceModel.layerX)
        }
    }
}

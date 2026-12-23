import SwiftUI

/// dVPN: a packet goes device, entry, exit, service and back, swelling each node it pauses in.
/// Mixnet: two packets cross the three mix layers and come home; the route changes each pass.
/// Decorative. `lit` is true only while connected; `playing` runs the packet motion.
public struct MarkerFace: View {
    public let mode: ArcProgressMode
    public let lit: Bool
    public let playing: Bool
    public let litColor: Color
    public let unlitColor: Color

    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.scenePhase) private var scenePhase
    @State private var playStart = Date()
    @State private var isOnScreen = true

    public init(mode: ArcProgressMode, lit: Bool, playing: Bool, litColor: Color, unlitColor: Color) {
        self.mode = mode
        self.lit = lit
        self.playing = playing
        self.litColor = litColor
        self.unlitColor = unlitColor
    }

    public var body: some View {
        // the hooks sit on a stable ZStack, not on the branches, so a branch swap cannot flip isOnScreen
        ZStack { content }
            .accessibilityHidden(true)
            .onAppear { isOnScreen = true }
            .onDisappear { isOnScreen = false }
            .onChange(of: isPlaying) { _, newValue in
                if newValue {
                    playStart = Date()
                }
            }
            .onChange(of: mode) { _, _ in
                playStart = Date()
            }
    }
}

private extension MarkerFace {
    /// Plays only while visible: scene active and on screen.
    var isPlaying: Bool {
        lit && playing && !reduceMotion && scenePhase == .active && isOnScreen
    }

    @ViewBuilder
    var content: some View {
        if isPlaying {
            let start = playStart
            TimelineView(.animation(minimumInterval: 1.0 / 30.0)) { context in
                canvas(elapsed: max(0, context.date.timeIntervalSince(start)))
            }
        } else {
            canvas(elapsed: nil)
        }
    }

    func canvas(elapsed: TimeInterval?) -> some View {
        let mode = mode
        let lit = lit
        let color = lit ? litColor : unlitColor
        return Canvas { context, size in
            let scale = min(size.width, size.height) / MarkerFaceModel.box
            context.scaleBy(x: scale, y: scale)
            switch mode {
            case .fast:
                MarkerFaceModel.drawDvpn(in: context, color: color, lit: lit, elapsed: elapsed)
            case .anonymous:
                MarkerFaceModel.drawMixnet(in: context, color: color, lit: lit, elapsed: elapsed)
            }
        }
    }
}

/// Marker v1.2c, matching Android. Geometry is in an 86 x 86 box, times in seconds.
enum MarkerFaceModel {
    static let box: CGFloat = 86
    static let midY: CGFloat = 43
    static let packetRadius: CGFloat = 2.064

    // MARK: - dVPN

    static let device = CGPoint(x: 3.225, y: midY)
    static let entry = CGPoint(x: 22.575, y: midY)
    static let exit = CGPoint(x: 63.425, y: midY)
    static let service = CGPoint(x: 82.775, y: midY)

    static let endRingRadius: CGFloat = 2.365
    static let endRingStroke: CGFloat = 1.1825
    static let endRingOpacity = 0.7
    static let gatewayRadius: CGFloat = 6.45
    static let laneStroke: CGFloat = 1.204
    static let laneOpacity = 0.24
    static let laneBow: CGFloat = 8.2417
    static let laneReach: CGFloat = 13.6167

    static let hopDuration: TimeInterval = 0.3
    static let tunnelDuration: TimeInterval = 0.6
    static let pauseDuration: TimeInterval = 0.35
    static let swell: CGFloat = 0.3

    enum Leg: Equatable {
        case pause(CGPoint)
        case hop(from: CGPoint, to: CGPoint)
        /// Entry to exit over the lane bowed by `bow`; reversed runs exit to entry.
        case tunnel(bow: CGFloat, reversed: Bool)

        var duration: TimeInterval {
            switch self {
            case .pause:
                return MarkerFaceModel.pauseDuration
            case .hop:
                return MarkerFaceModel.hopDuration
            case .tunnel:
                return MarkerFaceModel.tunnelDuration
            }
        }
    }

    /// Out over the upper lane, back over the lower one.
    static let dvpnLegs: [Leg] = [
        .pause(device),
        .hop(from: device, to: entry),
        .pause(entry),
        .tunnel(bow: -laneBow, reversed: false),
        .pause(exit),
        .hop(from: exit, to: service),
        .pause(service),
        .hop(from: service, to: exit),
        .pause(exit),
        .tunnel(bow: laneBow, reversed: true),
        .pause(entry),
        .hop(from: entry, to: device)
    ]
    static let dvpnLoop = dvpnLegs.reduce(0) { $0 + $1.duration }

    struct DvpnFrame: Equatable {
        var packet: CGPoint?
        var swellNode: CGPoint?
        var swell: CGFloat = 0
    }

    /// Packet position, or the node swelling while the packet rests in it; still when `elapsed` is nil.
    static func dvpnFrame(elapsed: TimeInterval?) -> DvpnFrame {
        guard let elapsed else {
            return DvpnFrame()
        }
        var time = elapsed.truncatingRemainder(dividingBy: dvpnLoop)
        var leg = dvpnLegs[0]
        for next in dvpnLegs {
            leg = next
            if time < leg.duration {
                break
            }
            time -= leg.duration
        }
        let fraction = CGFloat(min(1, time / leg.duration))
        switch leg {
        case let .pause(node):
            return DvpnFrame(swellNode: node, swell: sin(.pi * fraction))
        case let .hop(from, to):
            return DvpnFrame(packet: lerp(from, to, fastOutSlowIn(fraction)))
        case let .tunnel(bow, reversed):
            let eased = fastOutSlowIn(fraction)
            return DvpnFrame(packet: lanePoint(bow: bow, t: reversed ? 1 - eased : eased))
        }
    }

    /// Cubic lane from entry (t = 0) to exit (t = 1).
    static func lanePoint(bow: CGFloat, t: CGFloat) -> CGPoint {
        let u = 1 - t
        let x = u * u * u * entry.x
            + 3 * u * u * t * (entry.x + laneReach)
            + 3 * u * t * t * (exit.x - laneReach)
            + t * t * t * exit.x
        return CGPoint(x: x, y: midY + 3 * u * t * bow)
    }

    static let dvpnLanes: Path = {
        var path = Path()
        path.move(to: CGPoint(x: device.x + endRingRadius, y: midY))
        path.addLine(to: entry)
        for bow in [-laneBow, laneBow] {
            path.move(to: entry)
            path.addCurve(
                to: exit,
                control1: CGPoint(x: entry.x + laneReach, y: midY + bow),
                control2: CGPoint(x: exit.x - laneReach, y: midY + bow)
            )
        }
        path.addLine(to: CGPoint(x: service.x - endRingRadius, y: midY))
        return path
    }()

    static func drawDvpn(in context: GraphicsContext, color: Color, lit: Bool, elapsed: TimeInterval?) {
        let frame = dvpnFrame(elapsed: elapsed)
        func grow(_ node: CGPoint) -> CGFloat {
            node == frame.swellNode ? 1 + swell * frame.swell : 1
        }

        context.stroke(
            dvpnLanes,
            with: .color(color.opacity(emphasis(lit: lit, laneOpacity))),
            style: StrokeStyle(lineWidth: laneStroke, lineCap: .round)
        )
        if let packet = frame.packet {
            context.fill(circle(packet, packetRadius), with: .color(color))
        }
        for node in [device, service] {
            context.stroke(
                circle(node, endRingRadius * grow(node)),
                with: .color(color.opacity(emphasis(lit: lit, endRingOpacity))),
                lineWidth: endRingStroke
            )
        }
        for node in [entry, exit] {
            context.fill(circle(node, gatewayRadius * grow(node)), with: .color(color))
        }
    }

    // MARK: - Mixnet

    static let mixEntry = CGPoint(x: 8.6, y: midY)
    static let mixExit = CGPoint(x: 77.4, y: midY)
    static let layerX: [CGFloat] = [25.8, 43, 60.2]
    static let layerY: [CGFloat] = [23.65, 43, 62.35]
    static let solidRadius: CGFloat = 4.945
    static let hollowRadius: CGFloat = 3.7625
    static let hollowStroke: CGFloat = 1.6125
    static let routeStroke: CGFloat = 1.29
    static let routeOpacity = 0.3

    static let mixCycle: TimeInterval = 3
    static let mixCrossfade: TimeInterval = 0.45
    static let mixPeriod = mixCycle + mixCrossfade

    /// The trail is the packet's earlier positions, so it stretches with speed.
    static let trailStep: TimeInterval = 0.045
    static let trailOpacity: [Double] = [1, 0.45, 0.25, 0.12]
    static let trailSize: [CGFloat] = [1, 0.85, 0.7, 0.55]

    struct MixRoute {
        /// The row taken in each mix layer.
        let rows: [Int]
        let points: [CGPoint]
        let length: CGFloat
        private let segments: [CGFloat]

        init(rows: [Int]) {
            self.rows = rows
            let layers = rows.enumerated().map { CGPoint(x: MarkerFaceModel.layerX[$0.offset], y: MarkerFaceModel.layerY[$0.element]) }
            points = [MarkerFaceModel.mixEntry] + layers + [MarkerFaceModel.mixExit]
            segments = zip(points, points.dropFirst()).map { hypot($1.x - $0.x, $1.y - $0.y) }
            length = segments.reduce(0, +)
        }

        var path: Path {
            var path = Path()
            path.addLines(points)
            return path
        }

        func uses(layer: Int, row: Int) -> Bool {
            rows[layer] == row
        }

        func point(at distance: CGFloat) -> CGPoint {
            var left = min(max(distance, 0), length)
            for (index, segment) in segments.enumerated() {
                if left <= segment {
                    return MarkerFaceModel.lerp(points[index], points[index + 1], left / segment)
                }
                left -= segment
            }
            return points[points.count - 1]
        }
    }

    /// The first route is the one shown at rest.
    static let mixRoutes: [MixRoute] = [[1, 0, 1], [0, 2, 0], [2, 1, 0], [1, 2, 1], [0, 1, 2]].map(MixRoute.init)

    struct MixFrame: Equatable {
        var route = 0
        var next = 1
        /// 0 to 1 while the route crossfades to `next`.
        var fade: CGFloat = 0
        /// Time into the current period.
        var time: TimeInterval = 0
    }

    static func mixFrame(elapsed: TimeInterval?) -> MixFrame {
        let elapsed = elapsed ?? 0
        let cycle = Int(elapsed / mixPeriod)
        let time = elapsed - Double(cycle) * mixPeriod
        return MixFrame(
            route: cycle % mixRoutes.count,
            next: (cycle + 1) % mixRoutes.count,
            fade: time >= mixCycle ? CGFloat((time - mixCycle) / mixCrossfade) : 0,
            time: time
        )
    }

    struct Packet: Equatable {
        let center: CGPoint
        let radius: CGFloat
        let opacity: Double
    }

    /// Both packets with their trails, oldest first; none while still or during the crossfade.
    static func mixPackets(elapsed: TimeInterval?) -> [Packet] {
        let frame = mixFrame(elapsed: elapsed)
        guard elapsed != nil, frame.time < mixCycle else {
            return []
        }
        let route = mixRoutes[frame.route]
        var packets: [Packet] = []
        for step in trailOpacity.indices.reversed() {
            let at = frame.time - Double(step) * trailStep
            guard at >= 0 else {
                continue
            }
            let distance = outAndBack(at / mixCycle) * route.length
            let radius = packetRadius * trailSize[step]
            packets.append(Packet(center: route.point(at: distance), radius: radius, opacity: trailOpacity[step]))
            packets.append(Packet(center: route.point(at: route.length - distance), radius: radius, opacity: trailOpacity[step]))
        }
        return packets
    }

    /// 0 at home, 1 at the far end.
    static func outAndBack(_ fraction: Double) -> CGFloat {
        CGFloat((1 - cos(2 * .pi * fraction)) / 2)
    }

    /// Unlit shows no route; lit but still shows the first route.
    static func drawMixnet(in context: GraphicsContext, color: Color, lit: Bool, elapsed: TimeInterval?) {
        let frame = mixFrame(elapsed: elapsed)
        let route = mixRoutes[frame.route]
        let next = mixRoutes[frame.next]

        if lit {
            context.stroke(route.path, with: .color(color.opacity(routeOpacity * Double(1 - frame.fade))), lineWidth: routeStroke)
            if frame.fade > 0 {
                context.stroke(next.path, with: .color(color.opacity(routeOpacity * Double(frame.fade))), lineWidth: routeStroke)
            }
        }
        for layer in layerX.indices {
            for row in layerY.indices {
                let center = CGPoint(x: layerX[layer], y: layerY[row])
                var solid: CGFloat = 0
                if lit {
                    solid += route.uses(layer: layer, row: row) ? 1 - frame.fade : 0
                    solid += next.uses(layer: layer, row: row) ? frame.fade : 0
                }
                if solid < 1 {
                    context.stroke(
                        circle(center, hollowRadius),
                        with: .color(color.opacity(Double(1 - solid))),
                        lineWidth: hollowStroke
                    )
                }
                if solid > 0 {
                    context.fill(circle(center, solidRadius), with: .color(color.opacity(Double(solid))))
                }
            }
        }
        context.fill(circle(mixEntry, solidRadius), with: .color(color))
        context.fill(circle(mixExit, solidRadius), with: .color(color))

        for packet in mixPackets(elapsed: elapsed) {
            context.fill(circle(packet.center, packet.radius), with: .color(color.opacity(packet.opacity)))
        }
    }

    // MARK: - Helpers

    /// Unlit marks keep full opacity so they still read in the faint track colour.
    static func emphasis(lit: Bool, _ opacity: Double) -> Double {
        lit ? opacity : 1
    }

    /// Material FastOutSlowIn, cubic-bezier(0.4, 0, 0.2, 1).
    static func fastOutSlowIn(_ x: CGFloat) -> CGFloat {
        guard x > 0 else {
            return 0
        }
        guard x < 1 else {
            return 1
        }
        func bezier(_ s: CGFloat, _ p1: CGFloat, _ p2: CGFloat) -> CGFloat {
            3 * (1 - s) * (1 - s) * s * p1 + 3 * (1 - s) * s * s * p2 + s * s * s
        }
        var low: CGFloat = 0
        var high: CGFloat = 1
        for _ in 0..<24 {
            let mid = (low + high) / 2
            if bezier(mid, 0.4, 0.2) < x {
                low = mid
            } else {
                high = mid
            }
        }
        return bezier((low + high) / 2, 0, 1)
    }

    static func lerp(_ from: CGPoint, _ to: CGPoint, _ fraction: CGFloat) -> CGPoint {
        CGPoint(x: from.x + (to.x - from.x) * fraction, y: from.y + (to.y - from.y) * fraction)
    }

    static func circle(_ center: CGPoint, _ radius: CGFloat) -> Path {
        Path(ellipseIn: CGRect(x: center.x - radius, y: center.y - radius, width: radius * 2, height: radius * 2))
    }
}

import SwiftUI
import Theme

/// Three ring nodes lighting in turn, a dotted link flowing between the top two, or the landed check.
struct RouteGlyph: View {
    let landed: Bool
    let color: Color
    let size: CGFloat

    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var bounce = 0

    var body: some View {
        Group {
            if landed {
                Image(systemName: "checkmark.circle")
                    .font(.system(size: size * Constants.checkScale))
                    .foregroundStyle(Color.Nym.primary)
                    .symbolEffect(.bounce, options: .nonRepeating, value: reduceMotion ? 0 : bounce)
                    .onAppear { bounce += 1 }
            } else {
                TimelineView(.animation(paused: reduceMotion)) { context in
                    let seconds = context.date.timeIntervalSinceReferenceDate
                    let phase = reduceMotion ? 0 : seconds.truncatingRemainder(dividingBy: Constants.cycle) / Constants.cycle
                    Canvas { canvas, canvasSize in
                        draw(&canvas, unit: canvasSize.width / Constants.grid, phase: phase)
                    }
                }
            }
        }
        .frame(width: size, height: size)
    }

    private func draw(_ canvas: inout GraphicsContext, unit: CGFloat, phase: Double) {
        let nodes = Constants.nodes.map { CGPoint(x: $0.x * unit, y: $0.y * unit) }
        let radius = Constants.nodeRadius * unit
        let width = Constants.strokeWidth * unit
        let lit = nodes.indices.map { index -> Double in
            guard !reduceMotion else { return 1 }
            let distance = (phase - Double(index) / 3).truncatingRemainder(dividingBy: 1)
            let wrapped = distance < 0 ? distance + 1 : distance
            return Constants.dimAlpha + (1 - Constants.dimAlpha) * (1 - min(wrapped * 3, 1))
        }
        for (from, to, dotted) in [(0, 1, true), (0, 2, false), (1, 2, false)] {
            let dx = nodes[to].x - nodes[from].x
            let dy = nodes[to].y - nodes[from].y
            let length = (dx * dx + dy * dy).squareRoot()
            let inset = radius + width
            var path = Path()
            path.move(to: CGPoint(x: nodes[from].x + dx / length * inset, y: nodes[from].y + dy / length * inset))
            path.addLine(to: CGPoint(x: nodes[to].x - dx / length * inset, y: nodes[to].y - dy / length * inset))
            let style = StrokeStyle(
                lineWidth: width,
                lineCap: .round,
                dash: dotted ? [1.5 * unit, 3 * unit] : [],
                dashPhase: dotted ? -phase * 4.5 * unit : 0
            )
            canvas.stroke(path, with: .color(color.opacity(max(lit[from], lit[to]))), style: style)
        }
        for (index, center) in nodes.enumerated() {
            let rect = CGRect(x: center.x - radius, y: center.y - radius, width: radius * 2, height: radius * 2)
            canvas.stroke(Path(ellipseIn: rect), with: .color(color.opacity(lit[index])), lineWidth: width)
        }
    }

    private enum Constants {
        static let grid: CGFloat = 28
        static let nodes = [CGPoint(x: 5, y: 8), CGPoint(x: 23, y: 8), CGPoint(x: 14, y: 22)]
        static let nodeRadius: CGFloat = 3
        static let strokeWidth: CGFloat = 1.6
        static let dimAlpha: Double = 0.35
        static let cycle: Double = 1.5
        static let checkScale: CGFloat = 0.9
    }
}

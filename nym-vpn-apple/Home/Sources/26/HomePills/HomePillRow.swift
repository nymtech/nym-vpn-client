import SwiftUI
import UIComponents

/// Wraps into centred rows; past two rows it scrolls, with a fade at the bottom while more is below.
struct HomePillRow: View {
    static let gap: CGFloat = 5
    /// Two rows of 24pt pills.
    static let maxHeight: CGFloat = 24 * 2 + gap

    let pills: [HomePill]
    let onTap: (HomePill) -> Void

    @State private var contentHeight: CGFloat = 0
    @State private var scrollOffset: CGFloat = 0

    private var canScrollForward: Bool {
        contentHeight - scrollOffset > Self.maxHeight + 0.5
    }

    var body: some View {
        ScrollView(.vertical) {
            CenteredFlowLayout(spacing: Self.gap, lineSpacing: Self.gap) {
                ForEach(pills, id: \.self) { pill in
                    Pill(label: pill.label, value: pill.value) { onTap(pill) }
                }
            }
            .frame(maxWidth: .infinity)
            .onGeometryChange(for: CGRect.self) { $0.frame(in: .named(Self.space)) } action: { frame in
                contentHeight = frame.height
                scrollOffset = -frame.minY
            }
        }
        .coordinateSpace(name: Self.space)
        .scrollIndicators(.never)
        .scrollDisabled(contentHeight <= Self.maxHeight)
        .frame(height: min(contentHeight, Self.maxHeight))
        .mask {
            LinearGradient(
                stops: [
                    .init(color: .black, location: 0.7),
                    .init(color: canScrollForward ? .clear : .black, location: 1)
                ],
                startPoint: .top,
                endPoint: .bottom
            )
        }
    }

    private static let space = "homePillRow"
}

import SwiftUI
import Theme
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

    /// Toward a 44pt hit area on iOS. Wrapped rows grow only across the gap, so a pill never takes taps on the one below.
    private var hitSlop: CGFloat {
#if os(iOS)
        contentHeight > Pill.height ? Self.gap : (44 - Pill.height) / 2
#else
        0
#endif
    }

    private var canScrollForward: Bool {
        contentHeight - scrollOffset > Self.maxHeight + 0.5
    }

    var body: some View {
        ScrollView(.vertical) {
            CenteredFlowLayout(spacing: Self.gap, lineSpacing: Self.gap) {
                ForEach(pills, id: \.self) { pill in
                    Pill(
                        label: pill.label,
                        value: pill.value,
                        accessibilityHint: "homePill.hint".localizedString,
                        hitSlop: hitSlop
                    ) { onTap(pill) }
                }
            }
            .frame(maxWidth: .infinity)
            .onGeometryChange(for: CGRect.self) { $0.frame(in: .named(Self.space)) } action: { frame in
                contentHeight = frame.height
                scrollOffset = hitSlop - frame.minY
            }
            // room for the pills' hit area, so the scroll view doesn't cut it off
            .padding(.vertical, hitSlop)
        }
        .coordinateSpace(name: Self.space)
        .scrollIndicators(.never)
        .scrollDisabled(contentHeight <= Self.maxHeight)
        .frame(height: min(contentHeight, Self.maxHeight) + 2 * hitSlop)
        .padding(.vertical, -hitSlop)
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

import SwiftUI
import Theme

/// Label and value on one line. Tappable when `action` is set.
public struct Pill: View {
    /// Added above and below a tappable pill's hit area, without changing its layout.
#if os(iOS)
    public static let hitSlop: CGFloat = (44 - height) / 2
#else
    public static let hitSlop: CGFloat = 0
#endif
    private static let height: CGFloat = 24

    private let label: String
    private let value: String
    private let accessibilityHint: String?
    private let action: (() -> Void)?

    @State private var isHovered = false

    public init(label: String, value: String, accessibilityHint: String? = nil, action: (() -> Void)? = nil) {
        self.label = label
        self.value = value
        self.accessibilityHint = accessibilityHint
        self.action = action
    }

    public var body: some View {
        if let action {
            Button(action: action) {
                content
                    .padding(.vertical, Self.hitSlop)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .padding(.vertical, -Self.hitSlop)
            .accessibilityHint(accessibilityHint ?? "")
#if os(macOS)
            .onHover { isHovered = $0 }
            .opacity(isHovered ? 0.7 : 1)
#endif
        } else {
            content
        }
    }

    private var content: some View {
        HStack(spacing: 6) {
            Text(label)
                .nymTextStyle(.pillLabel)
                .foregroundStyle(Color.Nym.textSecondary)
            Text(value)
                .nymTextStyle(.pillValue)
                .foregroundStyle(Color.Nym.textPrimary)
        }
        .lineLimit(1)
        .padding(.horizontal, 10)
        .frame(minHeight: Self.height)
        .background(Color.Nym.pillFill, in: RoundedRectangle(cornerRadius: Self.height / 2))
        .accessibilityElement(children: .combine)
    }
}

#Preview {
    VStack(spacing: 8) {
        Pill(label: "Exit IP", value: "203.0.113.42")
        Pill(label: "DNS", value: "Custom") {}
    }
    .padding()
    .background(Color.Nym.background)
}

import SwiftUI
import Theme

/// Label and value on one line. Tappable when `action` is set.
public struct Pill: View {
    private let label: String
    private let value: String
    private let action: (() -> Void)?

    @State private var isHovered = false

    public init(label: String, value: String, action: (() -> Void)? = nil) {
        self.label = label
        self.value = value
        self.action = action
    }

    public var body: some View {
        if let action {
            Button(action: action) {
                content
            }
            .buttonStyle(.plain)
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
        .frame(minHeight: 24)
        .background(Color.Nym.pillFill, in: RoundedRectangle(cornerRadius: 12))
        .contentShape(RoundedRectangle(cornerRadius: 12))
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

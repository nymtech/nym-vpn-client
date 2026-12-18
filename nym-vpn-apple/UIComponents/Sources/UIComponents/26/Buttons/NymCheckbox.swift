import SwiftUI
import Theme

/// A checkbox with its label; the whole row toggles it.
public struct NymCheckbox: View {
    private let label: String
    private let isEnabled: Bool
    private let labelColor: Color
    @Binding private var isOn: Bool

    public init(
        _ label: String,
        isOn: Binding<Bool>,
        isEnabled: Bool = true,
        labelColor: Color = Color.Nym.textPrimary
    ) {
        self.label = label
        self.isEnabled = isEnabled
        self.labelColor = labelColor
        _isOn = isOn
    }

    public var body: some View {
        Button {
            isOn.toggle()
        } label: {
            HStack(spacing: NymSpacing.medium) {
                Image(systemName: isOn ? "checkmark.square.fill" : "square")
                    .font(.system(size: Constants.boxSize))
                    .foregroundStyle(isOn ? Color.Nym.primary : labelColor)
                Text(label)
                    .nymTextStyle(.bodyDefault)
                    .foregroundStyle(labelColor)
                    .multilineTextAlignment(.leading)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .frame(minHeight: Constants.minHeight)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(!isEnabled)
        .opacity(isEnabled ? 1 : Constants.disabledOpacity)
        // Read as a toggle with its state, not as a button.
        .accessibilityRepresentation {
            Toggle(label, isOn: $isOn)
                .disabled(!isEnabled)
        }
    }
}

private extension NymCheckbox {
    enum Constants {
        static let boxSize: CGFloat = 20
        static let minHeight: CGFloat = 44
        static let disabledOpacity: Double = 0.5
    }
}

import Foundation
import SwiftUI
import Theme

public final class SettingsListItemViewModel: ObservableObject, Hashable {
    public enum Accessory: Hashable {
        case arrow
        case toggle(isOn: Binding<Bool>, isDisabled: Bool = false)
        case externalLink
        case copy
        case empty

        public func hash(into hasher: inout Hasher) {
            switch self {
            case .arrow:
                hasher.combine(0)
            case let .toggle(_, isDisabled):
                hasher.combine(1)
                hasher.combine(isDisabled)
            case .externalLink:
                hasher.combine(2)
            case .copy:
                hasher.combine(3)
            case .empty:
                hasher.combine(4)
            }
        }

        public static func == (lhs: Accessory, rhs: Accessory) -> Bool {
            switch (lhs, rhs) {
            case (.arrow, .arrow), (.externalLink, .externalLink), (.copy, .copy), (.empty, .empty):
                true
            case let (.toggle(_, lhsDisabled), .toggle(_, rhsDisabled)):
                lhsDisabled == rhsDisabled
            default:
                false
            }
        }

        var imageName: String? {
            switch self {
            case .arrow:
                "arrowRight"
            case .externalLink:
                "externalLink"
            case .copy:
                "copy"
            case .toggle, .empty:
                nil
            }
        }

        var imageColor: Color {
            switch self {
            case .arrow, .toggle, .copy:
                Color.Nym.textSecondary
            case .externalLink:
                Color.Nym.textSecondary
            case .empty:
                .clear
            }
        }

        public var isToggle: Bool {
            guard case .toggle = self else { return false }
            return true
        }

        var accessibilityHint: String {
            switch self {
            case .toggle:
                "accessibility.doubleTap.toggle".localizedString
            case .externalLink:
                "accessibility.doubleTap.externalLink".localizedString
            case .copy:
                "accessibility.doubleTap.copy".localizedString
            case .arrow, .empty:
                ""
            }
        }

        var accessibilityValue: String {
            switch self {
            case let .toggle(isOn, isDisabled):
                let value = isOn.wrappedValue ? "general.on".localizedString : "general.off".localizedString
                if isDisabled {
                    return "\(value) \("accessibility.dimmed".localizedString)"
                } else {
                    return value
                }
            case .arrow, .externalLink, .copy, .empty:
                return ""
            }
        }
    }

    public enum ItemType {
        case regular
        case destructive

        public var backgroundColor: Color {
            switch self {
            case .regular:
                Color.Nym.surface
            case .destructive:
                Color.Nym.error.opacity(0.1)
            }
        }

        public var strokeColor: Color {
            switch self {
            case .regular:
                Color.Nym.surface
            case .destructive:
                Color.Nym.error
            }
        }
    }

    public let title: String
    let multilineText: AttributedString?
    let imageName: String?
    let systemImageName: String?
    let badge: String?
    public let type: ItemType
    let isHoveredHighlightDisabled: Bool
    let accessory: Accessory
    let action: (() -> Void)
    /// Names of settings drawn on the subpage this row opens, so search can reach them.
    /// Read when search runs, so a keyword follows the setting that shows or hides its control.
    public let searchKeywords: @MainActor () -> [String]

    @Published public var subtitle: AttributedString?
    var position: SettingsListItemPosition

    public init(
        accessory: Accessory,
        title: String,
        subtitle: String? = nil,
        attributtedSubtitle: AttributedString? = nil,
        multilineText: AttributedString? = nil,
        imageName: String? = nil,
        systemImageName: String? = nil,
        badge: String? = nil,
        type: ItemType = .regular,
        isHoveredHighlightDisabled: Bool = false,
        position: SettingsListItemPosition = SettingsListItemPosition(isFirst: false, isLast: false),
        searchKeywords: @escaping @MainActor () -> [String] = { [] },
        action: @escaping (() -> Void)
    ) {
        self.title = title
        if let subtitle {
            self.subtitle = AttributedString(subtitle)
        } else if let attributtedSubtitle {
            self.subtitle = attributtedSubtitle
        } else {
            self.subtitle = nil
        }
        self.multilineText = multilineText
        self.imageName = imageName
        self.systemImageName = systemImageName
        self.badge = badge
        self.type = type
        self.accessory = accessory
        self.isHoveredHighlightDisabled = isHoveredHighlightDisabled
        self.position = position
        self.searchKeywords = searchKeywords
        self.action = action
    }

    /// A copy of this row showing `subtitle` in place of its own, for example a search hint.
    public func withSubtitle(_ subtitle: String) -> SettingsListItemViewModel {
        SettingsListItemViewModel(
            accessory: accessory,
            title: title,
            subtitle: subtitle,
            multilineText: multilineText,
            imageName: imageName,
            systemImageName: systemImageName,
            badge: badge,
            type: type,
            isHoveredHighlightDisabled: isHoveredHighlightDisabled,
            position: position,
            searchKeywords: searchKeywords,
            action: action
        )
    }

    public var topRadius: CGFloat {
        if position.isFirst {
            return CGFloat(12)
        } else {
            return CGFloat(0)
        }
    }

    public var bottomRadius: CGFloat {
        if position.isLast {
            return CGFloat(12)
        } else {
            return CGFloat(0)
        }
    }

    public func hash(into hasher: inout Hasher) {
        hasher.combine(title)
        hasher.combine(subtitle)
        hasher.combine(imageName)
        hasher.combine(badge)
        hasher.combine(accessory)
    }

    public static func == (lhs: SettingsListItemViewModel, rhs: SettingsListItemViewModel) -> Bool {
        lhs.hashValue == rhs.hashValue
    }
}

public struct SettingsListItemPosition: Hashable {
    public var isFirst: Bool
    public var isLast: Bool

    public init(isFirst: Bool, isLast: Bool) {
        self.isFirst = isFirst
        self.isLast = isLast
    }
}

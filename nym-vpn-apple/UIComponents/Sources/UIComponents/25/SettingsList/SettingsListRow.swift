import Foundation

public final class SettingsListRow<ID: Hashable>: SettingsListItemViewModel {
    public init(
        id: ID,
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
        isHighlighted: Bool = false,
        position: SettingsListItemPosition = SettingsListItemPosition(isFirst: false, isLast: false),
        searchKeywords: [String] = [],
        action: @escaping (() -> Void)
    ) {
        super.init(
            id: AnyHashable(id),
            accessory: accessory,
            title: title,
            subtitle: subtitle,
            attributtedSubtitle: attributtedSubtitle,
            multilineText: multilineText,
            imageName: imageName,
            systemImageName: systemImageName,
            badge: badge,
            type: type,
            isHoveredHighlightDisabled: isHoveredHighlightDisabled,
            isHighlighted: isHighlighted,
            position: position,
            searchKeywords: searchKeywords,
            action: action
        )
    }
}

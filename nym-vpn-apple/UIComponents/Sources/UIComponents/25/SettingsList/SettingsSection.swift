import Foundation

public protocol SettingsSectionKind: Hashable {}

/// Row ids of one section; the section kind comes from the row type.
public protocol SettingsRowKind: Hashable {
    associatedtype SectionKind: SettingsSectionKind
    static var sectionKind: SectionKind { get }
}

public struct SettingsSection<RowKind: SettingsRowKind> {
    public let viewModels: [SettingsListRow<RowKind>]

    public var kind: RowKind.SectionKind { RowKind.sectionKind }

    public init(viewModels: [SettingsListRow<RowKind>]) {
        assert(Set(viewModels.map(\.id)).count == viewModels.count, "Duplicate row ids in \(RowKind.sectionKind)")
        self.viewModels = viewModels
    }
}

public struct AnySettingsSection<Kind: SettingsSectionKind>: Identifiable {
    public let kind: Kind
    public let viewModels: [SettingsListItemViewModel]

    public var id: Kind { kind }

    public init<RowKind>(_ section: SettingsSection<RowKind>) where RowKind.SectionKind == Kind {
        kind = section.kind
        viewModels = section.viewModels
    }

    private init(kind: Kind, viewModels: [SettingsListItemViewModel]) {
        self.kind = kind
        self.viewModels = viewModels
    }

    /// The rows `transform` keeps, in order; it can swap a row for a copy with the same id.
    public func compactMap(_ transform: (SettingsListItemViewModel) -> SettingsListItemViewModel?) -> AnySettingsSection {
        AnySettingsSection(kind: kind, viewModels: viewModels.compactMap(transform))
    }
}

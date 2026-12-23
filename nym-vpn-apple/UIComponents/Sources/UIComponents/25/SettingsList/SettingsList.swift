import SwiftUI
import Theme

public struct SettingsList<Kind: SettingsSectionKind>: View {
    private let viewModel: SettingsListViewModel<Kind>

    public init(viewModel: SettingsListViewModel<Kind>) {
        self.viewModel = viewModel
    }

    public var body: some View {
        ForEach(viewModel.sections) { section in
            VStack(spacing: 0) {
                ForEach(Array(section.viewModels.enumerated()), id: \.element.id) { index, viewModel in
                    SettingsListItem(
                        viewModel: updatePosition(for: viewModel, with: index, section: section),
                        subtitleOverride: self.viewModel.subtitleOverrides[viewModel.id]
                    )
                }
            }
            .padding(.bottom, NymSpacing.large)
        }
    }
}

private extension SettingsList {
    func updatePosition(
        for viewModel: SettingsListItemViewModel,
        with index: Int,
        section: AnySettingsSection<Kind>
    ) -> SettingsListItemViewModel {
        viewModel.position = SettingsListItemPosition(
            isFirst: isFirst(index: index, section: section),
            isLast: isLast(index: index, section: section)
        )
        return viewModel
    }

    func isFirst(index: Int, section: AnySettingsSection<Kind>) -> Bool {
        index == 0
    }

    func isLast(index: Int, section: AnySettingsSection<Kind>) -> Bool {
        index == section.viewModels.count - 1
    }
}

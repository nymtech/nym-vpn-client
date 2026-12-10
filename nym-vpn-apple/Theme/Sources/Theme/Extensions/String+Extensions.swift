import Foundation

public extension String {
    var localizedString: String {
        let catalog = String(localized: String.LocalizationValue(self), bundle: .main)
        if catalog != self {
            return catalog
        }
        return Bundle.main.localizedStringFallback(forKey: self)
    }

    /// A key with plural variations in the catalog, e.g. "%lld apps", formatted for `count`.
    func localizedPlural(_ count: Int) -> String {
        String.localizedStringWithFormat(NSLocalizedString(self, bundle: .main, comment: ""), count)
    }
}

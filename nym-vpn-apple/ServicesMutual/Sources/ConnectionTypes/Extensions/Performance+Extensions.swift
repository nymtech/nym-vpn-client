import Foundation
import NymVPNLib

extension Performance {
    public var lastUpdated: Date? {
        ISO8601DateFormatter().date(from: lastUpdatedUtc)
    }
}

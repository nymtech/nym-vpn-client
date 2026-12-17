import Foundation
import NymVPNLib

public extension AccountSummary {
    /// Builds a canned account summary for a "time-left" scenario.
    /// `daysRemaining == nil` ⇒ expired (inactive). Relocated from SantasViewModel
    /// so QA presets and tests share one factory.
    static func makeFake(
        daysRemaining: Int?,
        kind: NymVpnSubscriptionKind,
        isAutoRenew: Bool,
        baseAddress: String,
        now: Date = Date()
    ) -> AccountSummary {
        let isActive = (daysRemaining ?? -1) >= 0
        let validUntil = daysRemaining.map { now.addingTimeInterval(TimeInterval($0) * 86_400) }
        let subscription = Subscription(
            status: .active,
            subscription: NymVpnSubscription(
                createdOnUtc: now.ISO8601Format(),
                lastUpdatedUtc: now.ISO8601Format(),
                id: "fake-subscription",
                validUntilUtc: Int64((validUntil ?? now).timeIntervalSince1970),
                validFromUtc: Int64(now.timeIntervalSince1970),
                status: isActive ? "active" : "expired",
                kind: kind,
                isRecurring: isAutoRenew
            )
        )
        return AccountSummary(
            validUntilDate: validUntil,
            trafficUsedGb: nil,
            trafficLimitGb: nil,
            trafficResetDate: nil,
            accountAddress: baseAddress,
            cannonicalAccountAddress: nil,
            accountAuthMethod: [],
            isLinked: true,
            isActive: isActive,
            isAutoRenewEnabled: isAutoRenew,
            subscription: subscription
        )
    }
}

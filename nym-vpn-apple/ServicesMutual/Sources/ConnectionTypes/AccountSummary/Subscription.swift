import NymVPNLib

public typealias OuterSubscription = NymVPNLib.Subscription

public struct Subscription: Codable {
    public let status: NymVpnSubscriptionStatus
    public let subscription: VpnSubscription

    public init (status: NymVpnSubscriptionStatus, subscription: VpnSubscription) {
        self.status = status
        self.subscription = subscription
    }

    public init(from subscription: OuterSubscription) {
        self.status = subscription.status
        self.subscription = VpnSubscription(from: subscription.subscription)
    }
}

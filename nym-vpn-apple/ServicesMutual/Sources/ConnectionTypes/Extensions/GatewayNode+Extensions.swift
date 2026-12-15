import NymVPNLib

extension GatewayNode {
    public init(with gateway: Gateway) {
        self.init(
            id: gateway.identityKey,
            location: gateway.location,
            performance: gateway.performance,
            mixnetScore: GatewayNodeScore(with: gateway.performance?.mixnetScore),
            name: gateway.name,
            description: gateway.description,
            buildVersion: gateway.buildVersion,
            ipv4s: gateway.exitIpv4s,
            ipv6s: gateway.exitIpv6s,
            bridges: gateway.bridgeParams,
            operatorFamilyName: gateway.nodeFamilyName
        )
    }
}

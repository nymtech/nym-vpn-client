import NymVPNLib

public struct GatewayNodeASN: Codable, Hashable {
    public let asn: String
    public let asnName: String
    public let type: AsnKind

    public init(asn: String, asnName: String, type: AsnKind) {
        self.asn = asn
        self.asnName = asnName
        self.type = type
    }
}

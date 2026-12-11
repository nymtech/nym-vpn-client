import NymVPNLib
import Testing
@testable import ConnectionTypes

struct ExitIpTests {
    @Test func stripsThePortFromAnIpv4Endpoint() {
        #expect(TunnelConnectionData.host(of: "203.0.113.42:51820") == "203.0.113.42")
    }

    @Test func stripsBracketsAndPortFromAnIpv6Endpoint() {
        #expect(TunnelConnectionData.host(of: "[2001:db8::1]:51820") == "2001:db8::1")
    }

    @Test func keepsABareAddress() {
        #expect(TunnelConnectionData.host(of: "203.0.113.42") == "203.0.113.42")
        #expect(TunnelConnectionData.host(of: "2001:db8::1") == "2001:db8::1")
    }
}

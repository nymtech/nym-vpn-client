import Testing
import ConnectionTypes
import Settings
@testable import Home

struct HomePillTests {
    private func pills(_ change: (inout HomePill.Inputs) -> Void = { _ in }) -> [HomePill] {
        var inputs = HomePill.Inputs()
        change(&inputs)
        return HomePill.pills(for: inputs)
    }

    @Test func defaultsShowNoPills() {
        #expect(pills().isEmpty)
        #expect(pills { $0.isTwoHop = false }.isEmpty)
    }

    @Test func bridgeShowsInDvpnWhenNotOff() {
        #expect(pills { $0.bridgeMode = .auto } == [.bridge(mode: .auto, transport: .auto)])
        #expect(pills { $0.bridgeMode = .on; $0.transport = .ssh } == [.bridge(mode: .on, transport: .ssh)])
        #expect(pills { $0.isTwoHop = false; $0.bridgeMode = .on }.isEmpty)
    }

    @Test func tuningShowsInMixnetWhenNotDefault() {
        var tuning = MixnetTuningConfig.defaults
        tuning.disablePoissonRate = true
        #expect(pills { $0.isTwoHop = false; $0.mixnetTuning = tuning } == [.tuning])
        #expect(pills { $0.mixnetTuning = tuning }.isEmpty)
    }

    @Test func dnsShowsWhenCustom() {
        #expect(pills { $0.isCustomDnsEnabled = true } == [.dns])
    }

#if os(macOS)
    @Test func pillsKeepTheirOrder() {
        let all = pills {
            $0.bridgeMode = .on
            $0.bypassedApps = 2
            $0.geoExclusion = GeoExclusionConfig(isEnabled: true, excludedCountries: ["CN"])
            $0.isCustomDnsEnabled = true
        }
        #expect(all == [.bridge(mode: .on, transport: .auto), .splitTunnel(apps: 2), .excluded(regions: 1), .dns])
    }
#endif

    @Test func pillsOpenTheirSettingsPage() {
        #expect(HomePill.bridge(mode: .on, transport: .quic).destination.link == .censorship)
        #expect(HomePill.bridge(mode: .on, transport: .quic).destination.highlight == .censorship)
        #expect(HomePill.tuning.destination.link == .mixnetTuning)
        #expect(HomePill.dns.destination.highlight == .dns)
    }
}

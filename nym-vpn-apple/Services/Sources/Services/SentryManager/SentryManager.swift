import Combine
import Sentry
import ConnectionManager

@MainActor public final class SentryManager {
    private var vpnSettings: VpnSettings
    private var cancellables = Set<AnyCancellable>()

    public static let shared = SentryManager(vpnSettings: ConnectionManager.shared.vpnSettings)

    public init(vpnSettings: VpnSettings) {
        self.vpnSettings = vpnSettings
    }

    public func setup() {
        setupObservers()
    }

    private func setupObservers() {
        // @Published emits the current value on subscribe and the new value before it's stored.
        vpnSettings.$isSentryEnabled
            .removeDuplicates()
            .sink { [weak self] isEnabled in
                self?.configureSentry(isEnabled: isEnabled)
            }
            .store(in: &cancellables)
    }

    private func configureSentry(isEnabled: Bool) {
        if isEnabled {
            SentrySDK.start { options in
                options.dsn = "https://f860c307259ffe7827fa4ecdfaa8834f@o967446.ingest.us.sentry.io/4507135758237696"
                options.debug = false
                options.tracesSampleRate = 1.0
                options.sendDefaultPii = false
            }
        } else {
            SentrySDK.close()
        }
    }
}

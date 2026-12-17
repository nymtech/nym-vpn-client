import Foundation
import SwiftUI
import Constants
import ConnectionTypes

@MainActor public final class AppSettings: ObservableObject {
    public static let shared = AppSettings()

    // Duplicated from MockMode — importing ConnectionManager here would cycle.
    static var isMockMode: Bool {
        #if MOCK_MODE
        return true
        #elseif DEBUG
        return ProcessInfo.processInfo.arguments.contains("-MOCK_MODE")
            || ProcessInfo.processInfo.arguments.contains("MOCK_MODE")
        #else
        return false
        #endif
    }

#if os(iOS)
    @AppStorage(AppSettingKey.currentAppearance.rawValue)
    public var currentAppearance: AppSetting.Appearance = .automatic {
        didSet {
            guard let keyWindow = AppSettings.keyWindow else { return }
            keyWindow.rootViewController?.overrideUserInterfaceStyle = currentAppearance.userInterfaceStyle
        }
    }
#else
    @AppStorage(AppSettingKey.currentAppearance.rawValue)
    public var currentAppearance: AppSetting.Appearance = .automatic {
        didSet {
            let appearance = currentAppearance.nsAppearance
            NSApp.appearance = appearance
            for window in NSApp.windows {
                window.appearance = appearance
            }
        }
    }

    @AppStorage(AppSettingKey.appMode.rawValue)
    public var appMode: AppSetting.AppMode = .both
#endif

    @AppStorage(AppSettingKey.credenitalExists.rawValue)
    public var isCredentialImported = false {
        didSet { isCredentialImportedPublisher = isCredentialImported }
    }

    @AppStorage(AppSettingKey.smallScreen.rawValue)
    public var isSmallScreen = false

    // Technical opt ins
    @AppStorage(AppSettingKey.welcomeScreenDidDisplay.rawValue)
    public var welcomeScreenDidDisplay = false

    @AppStorage(AppSettingKey.onboardingDidDisplay.rawValue)
    public var onboardingDidDisplay = false

    @AppStorage(AppSettingKey.connectionConfig.rawValue)
    public var connectionConfig: String?

    @AppStorage(AppSettingKey.countryStore.rawValue)
    public var countryStore: String?

    @AppStorage(AppSettingKey.currentEnv.rawValue, store: UserDefaults(suiteName: Constants.groupID.rawValue))
    public var currentEnv: String = "mainnet"

    @AppStorage(AppSettingKey.accountToken.rawValue)
    public var accountToken: String?

    @AppStorage(AppSettingKey.passphraseStored.rawValue)
    public var isPassphraseStored: Bool = false {
        didSet { isPassphraseStoredPublisher = isPassphraseStored }
    }

    @AppStorage(AppSettingKey.serverFamilyReminders.rawValue)
    public var serverFamilyRemindersEnabled = true {
        didSet { serverFamilyRemindersEnabledPublisher = serverFamilyRemindersEnabled }
    }

    @AppStorage(AppSettingKey.statisticsConnectionCount.rawValue)
    public var statisticsConnectionCount = 0

    @AppStorage(AppSettingKey.dismissedAppUpdateFloor.rawValue)
    public var dismissedAppUpdateFloor = ""

    @AppStorage(AppSettingKey.isMixnetTuningEnabled.rawValue)
    public var isMixnetTuningEnabled = false {
        didSet {
            isMixnetTuningEnabledPublisher = isMixnetTuningEnabled
        }
    }

    @AppStorage(AppSettingKey.isDebugLogsOn.rawValue, store: UserDefaults(suiteName: Constants.groupID.rawValue))
    public var isDebugLogsOn = false

    // Per-tier dismissal of the upcoming-expiry renewal reminder. The stored tier
    // is an `ExpiryReminderTier.rawValue`; `validUntil` scopes it to one expiry
    // window so a renewal (new validUntil) or a deeper tier re-arms the reminder.
    @AppStorage(AppSettingKey.expiryReminderDismissedTier.rawValue)
    public var expiryReminderDismissedTier: String = ""

    @AppStorage(AppSettingKey.expiryReminderDismissedValidUntil.rawValue)
    public var expiryReminderDismissedValidUntil: Double = 0

    @AppStorage(AppSettingKey.accountSummaryCache.rawValue)
    public var accountSummaryCache: String?

    @AppStorage(AppSettingKey.accountSummaryLastFetchedAt.rawValue)
    public var accountSummaryLastFetchedAt: Double = 0

    @AppStorage(AppSettingKey.oneClickDisplayMode.rawValue)
    public var oneClickDisplayModeRaw: String = "powerUser"

    public var accountSummary: AccountSummary? {
        get {
            guard let json = accountSummaryCache,
                  let data = json.data(using: .utf8)
            else {
                return nil
            }
            return try? JSONDecoder().decode(AccountSummary.self, from: data)
        }
        set {
            guard let newValue,
                  let data = try? JSONEncoder().encode(newValue),
                  let json = String(data: data, encoding: .utf8)
            else {
                accountSummaryCache = nil
                accountSummaryLastFetchedAt = 0
                return
            }
            accountSummaryCache = json
            accountSummaryLastFetchedAt = Date().timeIntervalSince1970
        }
    }

    // Observed values for view models
    @Published public var isCredentialImportedPublisher: Bool
    @Published public var isMixnetTuningEnabledPublisher: Bool
    @Published public var isPassphraseStoredPublisher: Bool
    @Published public var serverFamilyRemindersEnabledPublisher: Bool

    // Init ensures the *Publisher mirrors stored values* on launch.
    private init() {
        self.isCredentialImportedPublisher = false
        self.isMixnetTuningEnabledPublisher = false
        isPassphraseStoredPublisher = false
        serverFamilyRemindersEnabledPublisher = true

        // Seed a signed-in mock session so UI tests start on the home screen.
        if Self.isMockMode {
            isCredentialImported = true
            welcomeScreenDidDisplay = true
            onboardingDidDisplay = true
        }

        self.isCredentialImportedPublisher = self.isCredentialImported
        self.isMixnetTuningEnabledPublisher = self.isMixnetTuningEnabled
        self.isPassphraseStoredPublisher = self.isPassphraseStored
        self.serverFamilyRemindersEnabledPublisher = self.serverFamilyRemindersEnabled

        // Gateway lists used to be persisted here; drop the stale copy.
        UserDefaults.standard.removeObject(forKey: AppSettingKey.gatewayStore.rawValue)
    }

    public func resetUserDefaults() {
        let defaults = UserDefaults.standard
        let dictionary = defaults.dictionaryRepresentation()
        dictionary.keys.forEach { key in
            defaults.removeObject(forKey: key)
        }
    }
}

#if os(iOS)
private extension AppSettings {
    static var keyWindow: UIWindow? {
        UIApplication.shared.connectedScenes
            .compactMap { $0 as? UIWindowScene }
            .flatMap { $0.windows }
            .first(where: { $0.isKeyWindow })
    }
}
#endif

public enum AppSettingKey: String {
    case currentAppearance
    case appMode
    case errorReporting
    case credenitalExists
    case smallScreen
    case welcomeScreenDidDisplay
    case onboardingDidDisplay
    case lastConnectionIntent
    case currentEnv
    case countryStore
    case gatewayStore
    case accountToken
    case accountTokensByEnv
    case ipv6TrafficIsEnabled
    case statistics
    case statisticsConnectionCount
    case dismissedAppUpdateFloor
    case quic
    case bridgeMode
    case stealthApi
    case transportPreference
    case lanBypass
    case passphraseStored
    case connectionConfig
    case customDnsIsEnabled
    case customDns
    case isMixnetTuningEnabled
    case isAdBlockerEnabled
    case isDebugLogsOn
    case expiryReminderDismissedTier
    case expiryReminderDismissedValidUntil
    case accountSummaryCache
    case accountSummaryLastFetchedAt
    case oneClickDisplayMode
    case serverFamilyReminders
}

extension Array: @retroactive RawRepresentable where Element: Codable {
    public init?(rawValue: String) {
        guard
            let data = rawValue.data(using: .utf8),
            let result = try? JSONDecoder().decode([Element].self, from: data)
        else { return nil }
        self = result
    }

    public var rawValue: String {
        guard
            let data = try? JSONEncoder().encode(self),
            let result = String(data: data, encoding: .utf8)
        else { return "" }
        return result
    }
}

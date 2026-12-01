import SwiftUI
import AppSettings
import Constants
#if os(macOS)
import ConnectionManager
import GRPCManager
#endif
import ImpactGenerator
import Theme
import UIComponents

public struct WelcomeOptInsView: View {

    @AppStorage(AppSettingKey.statistics.rawValue)
    private var isStatisticsEnabled = false

    @AppStorage(AppSettingKey.errorReporting.rawValue)
    private var isErrorReportingOn = false

    @EnvironmentObject private var appSettings: AppSettings
#if os(macOS)
    @EnvironmentObject private var connectionManager: ConnectionManager
    @EnvironmentObject private var grpcManager: GRPCManager
#endif

    @State private var infoContent: TelemetryInfoContent?
    @State private var didShowChoices = false

    /// Called with whether the choices were shown; on macOS they wait for nym-vpnd.
    private let onContinue: (_ didShowChoices: Bool) -> Void

    public init(onContinue: @escaping (_ didShowChoices: Bool) -> Void) {
        self.onContinue = onContinue
    }

    public var body: some View {
        VStack(spacing: NymSpacing.large) {
            logo
            VStack(spacing: AuthLayout.stackSpacing) {
                heading
                subtitle
                privacyLink
            }
            cards
            continueButton
        }
        .padding(.horizontal, NymSpacing.component)
        .padding(.vertical, AuthLayout.verticalPadding)
        .frame(maxWidth: .infinity)
#if os(iOS)
        // SentryManager observes this publisher; AppStorage alone would not reach it until relaunch.
        // On macOS the change goes through AppSettings, which publishes it already.
        .onChange(of: isErrorReportingOn) {
            appSettings.isErrorReportingOnPublisher = isErrorReportingOn
        }
#endif
        .sheet(item: $infoContent) { content in
            TelemetryInfoSheet(content: content) {
                infoContent = nil
            }
        }
    }
}

private extension WelcomeOptInsView {
    var logo: some View {
        GenericImage(imageName: "logoText")
            .frame(width: 100, height: 27)
            .accessibilityHidden(true)
    }

    var heading: some View {
        Text("welcomeOptIns.title".localizedString)
            .nymTextStyle(.titleScreen)
            .foregroundStyle(Color.Nym.textPrimary)
            .multilineTextAlignment(.center)
    }

    var subtitle: some View {
        Text("welcomeOptIns.subtitle".localizedString)
            .nymTextStyle(.bodyDefault)
            .foregroundStyle(Color.Nym.textSecondary)
            .multilineTextAlignment(.center)
            .padding(.horizontal, NymSpacing.component)
    }

    @ViewBuilder
    var privacyLink: some View {
        if let url = URL(string: Constants.privacyPolicyURL.rawValue) {
            Link(destination: url) {
                Text("welcomeOptIns.privacyLink".localizedString)
                    .nymTextStyle(.bodySmall)
                    .foregroundStyle(Color.Nym.info)
                    .underline()
            }
        }
    }

    @ViewBuilder
    var cards: some View {
#if os(macOS)
        // nym-vpnd owns these choices: ask only once it is up, and send each change to it.
        if grpcManager.isServing || connectionManager.isMockModeEnabled {
            optInCards(
                statistics: Binding(
                    get: { isStatisticsEnabled },
                    set: { connectionManager.setNetworkStatistics($0) }
                ),
                errorReporting: Binding(
                    get: { isErrorReportingOn },
                    set: { connectionManager.setErrorReporting($0) }
                )
            )
        } else {
            ProgressView()
        }
#else
        optInCards(statistics: $isStatisticsEnabled, errorReporting: $isErrorReportingOn)
#endif
    }

    func optInCards(statistics: Binding<Bool>, errorReporting: Binding<Bool>) -> some View {
        VStack(spacing: NymSpacing.small) {
            TelemetryOptInCard(
                icon: "chart.bar",
                title: "welcomeOptIns.connection.title".localizedString,
                subtitle: "welcomeOptIns.connection.subtitle".localizedString,
                isOn: statistics,
                onInfo: { infoContent = connectionInfo() }
            )
            TelemetryOptInCard(
                icon: "ladybug",
                title: "welcomeOptIns.monitoring.title".localizedString,
                subtitle: "welcomeOptIns.monitoring.subtitle".localizedString,
                note: TelemetryOptInCard.errorReportingRestartNote,
                isOn: errorReporting,
                onInfo: { infoContent = monitoringInfo() }
            )
        }
        .onAppear { didShowChoices = true }
    }

    func connectionInfo() -> TelemetryInfoContent {
        .telemetry(
            id: "connection",
            sharesKey: "welcomeOptIns.connection.shares",
            neverKey: "welcomeOptIns.connection.never",
            handlingKey: "welcomeOptIns.connection.handling"
        )
    }

    func monitoringInfo() -> TelemetryInfoContent {
        .telemetry(
            id: "monitoring",
            sharesKey: "welcomeOptIns.monitoring.shares",
            neverKey: "welcomeOptIns.monitoring.never",
            handlingKey: "welcomeOptIns.monitoring.handling"
        )
    }

    var continueButton: some View {
        NymButton("welcome.continue".localizedString, style: .primary) {
            ImpactGenerator.shared.softImpact()
            onContinue(didShowChoices)
        }
    }
}

#if DEBUG
#Preview {
    WelcomeOptInsView(onContinue: { _ in })
        .environmentObject(AppSettings.shared)
#if os(macOS)
        .environmentObject(ConnectionManager.shared)
        .environmentObject(GRPCManager.shared)
#endif
        .background(Color.Nym.surface)
}
#endif

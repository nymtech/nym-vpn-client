// The settings index (#7186). Type-only imports: tests load it without a page
import type { ParseKeys } from 'i18next';
import type { AppStore } from '../../store';
import type { Routes } from '../../types/routes';

export const labelNamespaces = [
  'settings',
  'common',
  'display',
  'welcome',
] as const;

// an i18n key with its namespace, as "namespace:key"
export type Label = Extract<
  ParseKeys<typeof labelNamespaces>,
  `${string}:${string}`
>;

export type Section =
  'account' | 'protection' | 'connection' | 'routing' | 'app' | 'help-data';

// the order of the sections below Account
export const sections = [
  'protection',
  'connection',
  'routing',
  'app',
  'help-data',
] as const satisfies Section[];

type Visible = (state: AppStore) => boolean;

type Definition<Id extends string> = {
  id: Id;
  label: Label;
  // left out when the page always shows the setting
  visible?: Visible;
};

type Entry<Id extends string> = Definition<Id> & {
  // none for Log out and Quit, which sit below the sections
  section?: Section;
  // the page that shows the setting
  route: Routes;
  // the rows that lead to that page, for display
  path: Label[];
};

export const settingsRoute = '/settings';

const on = <Id extends string>(
  section: Section | undefined,
  route: Routes,
  path: Label[],
  definitions: Definition<Id>[],
): Entry<Id>[] => definitions.map((d) => ({ ...d, section, route, path }));

// labels that are also a step in the path of other settings
const account: Label = 'settings:account.your-account';
const mixnetTuning: Label = 'settings:mixnet-tuning.title';
const antiCensorship: Label = 'settings:anti-censorship.title';
const bridgeTransport: Label =
  'settings:anti-censorship.transport-preference.label';
const profiles: Label = 'common:profiles.title';
const dns: Label = 'settings:dns.title';
const geoExclusion: Label = 'settings:geo-exclusion.title';
const appProxy: Label = 'settings:app-proxy.title';
const appearance: Label = 'common:appearance';
const displayTheme: Label = 'settings:display-theme';
const notifications: Label = 'settings:notifications.title';
const support: Label = 'settings:support.title';
const privacy: Label = 'settings:privacy.title';
const logs: Label = 'settings:logs.title';
const legal: Label = 'settings:legal.title';

const hasAccount: Visible = (s) => s.account;
// the Anti-censorship page is empty without one of these daemon flags
export const hasAntiCensorship: Visible = (s) =>
  s.backendFlags.quic || s.backendFlags.domainFronting;
const hasBridgeTransport: Visible = (s) =>
  hasAntiCensorship(s) &&
  s.backendFlags.bridgeTransports &&
  s.bridgeMode !== 'off';
const geoExclusionOn: Visible = (s) => s.geoExclusion.enabled;
const proxyConnected: Visible = (s) =>
  s.status?.state === 'idle' || s.status?.state === 'connected';

export const settings = [
  ...on(
    'account',
    settingsRoute,
    [],
    [
      { id: 'account', label: account, visible: hasAccount },
      {
        id: 'account.get-started',
        label: 'settings:account.get-started',
        visible: (s) => !s.account,
      },
      {
        id: 'account.choose-plan',
        label: 'settings:account.choose-plan',
        visible: (s) => s.account && s.accountState === 'no-subscription',
      },
    ],
  ),
  ...on(
    'account',
    '/settings/account',
    [account],
    [
      {
        id: 'account.manage-subscription',
        label: 'settings:account.manage-subscriptoin',
        visible: hasAccount,
      },
      {
        id: 'account.account-id',
        label: 'settings:account.account-id',
        visible: hasAccount,
      },
      {
        id: 'account.device-id',
        label: 'settings:account.device-id',
        visible: hasAccount,
      },
    ],
  ),

  ...on(
    'protection',
    settingsRoute,
    [],
    [
      { id: 'ad-block', label: 'settings:ad-block.title' },
      { id: 'killswitch', label: 'settings:killswitch.title' },
      { id: 'mixnet-tuning', label: mixnetTuning },
    ],
  ),
  ...on(
    'protection',
    '/settings/mixnet-tuning',
    [mixnetTuning],
    [
      {
        id: 'mixnet-tuning.continuous-traffic',
        label: 'settings:mixnet-tuning.continuous-traffic.title',
      },
      {
        id: 'mixnet-tuning.background-cover',
        label: 'settings:mixnet-tuning.background-cover.title',
      },
      {
        id: 'mixnet-tuning.mixing-delay',
        label: 'settings:mixnet-tuning.mixing-delay.title',
      },
    ],
  ),

  ...on(
    'connection',
    settingsRoute,
    [],
    [
      { id: 'ipv6-support', label: 'settings:ipv6-support.title' },
      { id: 'allow-lan', label: 'settings:allow-lan.title' },
      { id: 'conflict-detection', label: 'settings:conflict-detection.title' },
      { id: 'anti-censorship', label: antiCensorship },
      { id: 'profiles', label: profiles },
      { id: 'dns', label: dns },
    ],
  ),
  ...on(
    'connection',
    '/settings/anti-censorship',
    [antiCensorship],
    [
      {
        id: 'anti-censorship.bridge-mode',
        label: 'settings:anti-censorship.bridge-mode.label',
        visible: (s) => s.backendFlags.quic,
      },
      {
        id: 'anti-censorship.transport',
        label: bridgeTransport,
        visible: hasBridgeTransport,
      },
      {
        id: 'anti-censorship.stealth-api',
        label: 'settings:anti-censorship.stealth-api.label',
        visible: hasAntiCensorship,
      },
    ],
  ),
  ...on(
    'connection',
    '/settings/anti-censorship',
    [antiCensorship, bridgeTransport],
    [
      {
        id: 'anti-censorship.transport.quic',
        label:
          'settings:anti-censorship.transport-preference.options.quic.label',
        visible: hasBridgeTransport,
      },
      {
        id: 'anti-censorship.transport.tls',
        label:
          'settings:anti-censorship.transport-preference.options.tls.label',
        visible: hasBridgeTransport,
      },
      {
        id: 'anti-censorship.transport.ssh',
        label:
          'settings:anti-censorship.transport-preference.options.ssh.label',
        visible: hasBridgeTransport,
      },
    ],
  ),
  ...on(
    'connection',
    '/settings/profiles',
    [profiles],
    [
      { id: 'profiles.safest', label: 'common:profiles.safest.title' },
      {
        id: 'profiles.mostPrivate',
        label: 'common:profiles.mostPrivate.title',
      },
      { id: 'profiles.fastest', label: 'common:profiles.fastest.title' },
      { id: 'profiles.random', label: 'common:profiles.random.title' },
    ],
  ),
  ...on(
    'connection',
    '/settings/dns',
    [dns],
    [{ id: 'dns.custom', label: 'settings:dns.details.title' }],
  ),

  // no Split tunneling controls: they depend on the OS and daemon, not the store
  ...on(
    'routing',
    settingsRoute,
    [],
    [
      { id: 'split-tunneling', label: 'settings:split-tunneling.title' },
      { id: 'geo-exclusion', label: geoExclusion },
      { id: 'app-proxy', label: appProxy },
    ],
  ),
  ...on(
    'routing',
    '/settings/geo-exclusion',
    [geoExclusion],
    [
      { id: 'geo-exclusion.enable', label: 'settings:geo-exclusion.enable' },
      {
        id: 'geo-exclusion.port',
        label: 'settings:geo-exclusion.port.socks5-port',
        visible: geoExclusionOn,
      },
      {
        id: 'geo-exclusion.excluded-regions',
        label: 'settings:geo-exclusion.excluded-regions.title',
        visible: geoExclusionOn,
      },
      {
        id: 'geo-exclusion.setup-instructions',
        label: 'settings:geo-exclusion.setup-instructions.title',
        visible: geoExclusionOn,
      },
    ],
  ),
  ...on(
    'routing',
    '/settings/socks5',
    [appProxy],
    [
      { id: 'app-proxy.enable', label: 'settings:app-proxy.switch-title' },
      {
        id: 'app-proxy.socks5',
        label: 'settings:app-proxy.socks5.proxy-title',
      },
      {
        id: 'app-proxy.socks5-url',
        label: 'settings:app-proxy.socks5.url-title',
        visible: proxyConnected,
      },
      {
        id: 'app-proxy.http-rpc',
        label: 'settings:app-proxy.http-rpc.proxy-title',
      },
      {
        id: 'app-proxy.http-rpc-url',
        label: 'settings:app-proxy.http-rpc.url-title',
        visible: proxyConnected,
      },
    ],
  ),

  ...on(
    'app',
    settingsRoute,
    [],
    [
      { id: 'autostart', label: 'settings:autostart.title' },
      { id: 'appearance', label: appearance },
      { id: 'notifications', label: notifications },
    ],
  ),
  ...on(
    'app',
    '/settings/appearance',
    [appearance],
    [
      { id: 'appearance.language', label: 'common:language' },
      { id: 'appearance.display-theme', label: displayTheme },
    ],
  ),
  ...on(
    'app',
    '/settings/appearance/display',
    [appearance, displayTheme],
    [
      { id: 'appearance.theme.system', label: 'display:options.system' },
      { id: 'appearance.theme.light', label: 'display:options.light' },
      { id: 'appearance.theme.dark', label: 'display:options.dark' },
      { id: 'appearance.zoom', label: 'display:zoom-section-title' },
    ],
  ),
  ...on(
    'app',
    '/settings/notifications',
    [notifications],
    [
      {
        id: 'notifications.server-family-reminders',
        label: 'settings:notifications.server-family-reminders.title',
      },
      {
        id: 'notifications.desktop',
        label: 'settings:notifications.desktop-notifications.title',
      },
    ],
  ),

  ...on(
    'help-data',
    settingsRoute,
    [],
    [
      { id: 'support', label: support },
      { id: 'privacy', label: privacy },
      { id: 'legal', label: legal },
    ],
  ),
  ...on(
    'help-data',
    '/settings/support',
    [support],
    [
      { id: 'support.faq', label: 'settings:support.faq' },
      { id: 'support.contact', label: 'settings:support.contact' },
      { id: 'support.github', label: 'settings:support.github' },
      { id: 'support.matrix', label: 'settings:support.matrix' },
      { id: 'support.discord', label: 'settings:support.discord' },
      { id: 'support.telegram', label: 'settings:support.telegram' },
      { id: 'support.translation', label: 'settings:support.help.title' },
    ],
  ),
  ...on(
    'help-data',
    '/settings/data-privacy',
    [privacy],
    [
      { id: 'privacy.logs', label: logs },
      { id: 'privacy.diagnostic', label: 'settings:diagnostic.title' },
      { id: 'privacy.connection-quality', label: 'welcome:connection.label' },
      { id: 'privacy.errors', label: 'welcome:monitoring.label' },
    ],
  ),
  ...on(
    'help-data',
    '/settings/data-privacy/logs',
    [privacy, logs],
    [
      { id: 'logs.debug-logging', label: 'settings:logs.debug-logging.title' },
      { id: 'logs.app', label: 'settings:logs.app' },
      { id: 'logs.daemon', label: 'settings:logs.daemon' },
    ],
  ),
  ...on(
    'help-data',
    '/settings/legal',
    [legal],
    [
      { id: 'legal.tos', label: 'settings:legal.tos' },
      { id: 'legal.policy', label: 'settings:legal.policy' },
      {
        id: 'legal.licenses-rust',
        label: 'settings:legal.licenses-rust',
        visible: (s) => s.codeDepsRust.length > 0,
      },
      {
        id: 'legal.licenses-js',
        label: 'settings:legal.licenses-js',
        visible: (s) => s.codeDepsJs.length > 0,
      },
    ],
  ),

  ...on(
    undefined,
    settingsRoute,
    [],
    [
      { id: 'logout', label: 'settings:account.logout', visible: hasAccount },
      { id: 'quit', label: 'settings:quit' },
    ],
  ),
];

export type SettingId = (typeof settings)[number]['id'];

// the ids of the settings their pages show in this state
export const visibleSettings = (state: AppStore): SettingId[] =>
  settings.filter((s) => !s.visible || s.visible(state)).map((s) => s.id);

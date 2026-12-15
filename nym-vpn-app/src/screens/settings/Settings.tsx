import { ReactNode, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import { useAutostart, useToast } from '../../hooks';
import { routes } from '../../router';
import { dispatch, useMainState } from '../../store';
import { useExit } from '../../state';
import {
  BetaPill,
  Button,
  MsIcon,
  PageAnim,
  Switch,
  TextInput,
} from '../../ui';
import { AccountSettingRow, LogoutButton } from './account';
import { InfoData } from './info-data';
import SettingAnchor, { useVisibleSettings } from './SettingAnchor';
import SettingsGroup, { Setting } from './SettingsGroup';
import { fold, matchesText, matchesWordStart } from './search';
import {
  Section,
  SettingId,
  labelNamespaces,
  sections,
  settings,
  settingsRoute,
} from './settingsIndex';

function Settings() {
  const { ipv6Support, allowLan, enableAdBlocking, enableConflictDetection } =
    useMainState();
  const visible = useVisibleSettings();

  const navigate = useNavigate();
  const { t } = useTranslation(labelNamespaces);
  const { exit } = useExit();
  const { enabled: autostartEnabled, toggle: toggleAutostart } = useAutostart();
  const { add } = useToast();
  const [query, setQuery] = useState('');

  const handleAutostartChanged = async () => {
    await toggleAutostart();
  };

  const handleIpv6Support = async () => {
    const switched = !ipv6Support;
    try {
      await invoke('set_no_ipv6', { enabled: !switched });
      dispatch({ type: 'set-ipv6-support', enabled: switched });
    } catch (error) {
      console.error('[settings] IPv6 support error', error);
      add({
        title: t('ipv6-support.errors.failed'),
        type: 'error',
      });
    }
  };

  const handleAllowLan = async () => {
    const switched = !allowLan;
    try {
      await invoke('set_allow_lan', { enabled: switched });
      dispatch({ type: 'set-allow-lan', enabled: switched });
    } catch (error) {
      console.error('[settings] allow lan error', error);
      add({
        title: t('allow-lan.errors.failed'),
        type: 'error',
      });
    }
  };

  const handleAdBlock = async () => {
    const switched = !enableAdBlocking;
    try {
      await invoke('set_ad_block', { enabled: switched });
      dispatch({ type: 'set-enable-ad-blocking', enabled: switched });
    } catch (error) {
      console.error('[settings] ad block error', error);
      add({
        title: t('ad-block.errors.failed'),
        type: 'error',
      });
    }
  };

  const handleConflictDetection = async () => {
    const switched = !enableConflictDetection;
    try {
      await invoke('set_conflict_detection', { enabled: switched });
      dispatch({ type: 'set-enable-conflict-detection', enabled: switched });
    } catch (error) {
      console.error('[settings] conflict detection error', error);
      add({
        title: t('conflict-detection.errors.failed'),
        type: 'error',
      });
    }
  };
  const chevron = <MsIcon icon="chevron_right" className="text-text-primary" />;

  // looks and actions only: label, section and order come from the index
  const rows: Partial<Record<SettingId, Omit<Setting, 'title'>>> = {
    'ad-block': {
      desc: enableAdBlocking ? t('ad-block.desc-on') : t('ad-block.desc-off'),
      leadingIcon: 'gpp_maybe',
      onClick: handleAdBlock,
      trailing: <Switch checked={enableAdBlocking} onChange={handleAdBlock} />,
    },
    killswitch: {
      desc: t('killswitch.desc'),
      leadingIcon: 'remove_moderator',
    },
    'mixnet-tuning': {
      desc: t('mixnet-tuning.desc'),
      leadingIcon: 'visibility_off',
      onClick: () => navigate(routes.mixnetTuning),
      trailing: chevron,
    },
    'ipv6-support': {
      desc: t('ipv6-support.desc'),
      leadingIcon: 'language',
      onClick: handleIpv6Support,
      trailing: <Switch checked={ipv6Support} onChange={handleIpv6Support} />,
    },
    'allow-lan': {
      desc: t('allow-lan.desc'),
      leadingIcon: 'lan',
      onClick: handleAllowLan,
      trailing: <Switch checked={allowLan} onChange={handleAllowLan} />,
    },
    'conflict-detection': {
      desc: t('conflict-detection.desc'),
      leadingIcon: 'troubleshoot',
      onClick: handleConflictDetection,
      trailing: (
        <Switch
          checked={enableConflictDetection}
          onChange={handleConflictDetection}
        />
      ),
    },
    'anti-censorship': {
      leadingIcon: 'campaign',
      onClick: () => navigate(routes.antiCensorship),
      trailing: chevron,
    },
    profiles: {
      desc: t('profiles.menu-desc', { ns: 'common' }),
      leadingIcon: 'local_fire_department',
      onClick: () => navigate(routes.profiles),
      trailing: chevron,
    },
    dns: {
      leadingIcon: 'dns',
      onClick: () => navigate(routes.dns),
      trailing: chevron,
    },
    'split-tunneling': {
      leadingIcon: 'call_split',
      onClick: () =>
        navigate(routes.splitTunneling, { state: { resetScroll: true } }),
      trailing: chevron,
    },
    'geo-exclusion': {
      titleTrailing: <BetaPill />,
      desc: t('geo-exclusion.menu-desc'),
      leadingIcon: 'public',
      onClick: () => navigate(routes.geoExclusion),
      trailing: chevron,
    },
    'app-proxy': {
      titleTrailing: <BetaPill />,
      desc: t('app-proxy.menu-desc'),
      leadingIcon: 'alt_route',
      onClick: () => navigate(routes.socks5),
      trailing: chevron,
    },
    autostart: {
      desc: t('autostart.desc'),
      leadingIcon: 'rocket_launch',
      onClick: handleAutostartChanged,
      trailing: (
        <Switch checked={autostartEnabled} onChange={handleAutostartChanged} />
      ),
    },
    appearance: {
      leadingIcon: 'view_comfy',
      onClick: () => navigate(routes.appearance),
      trailing: chevron,
    },
    notifications: {
      leadingIcon: 'notifications',
      onClick: () => navigate(routes.notifications),
      trailing: chevron,
    },
    support: {
      leadingIcon: 'chat_bubble',
      onClick: () => navigate(routes.support),
      trailing: chevron,
    },
    privacy: {
      leadingIcon: 'privacy_tip',
      onClick: () =>
        navigate(routes.dataPrivacy, { state: { resetScroll: true } }),
      trailing: chevron,
    },
    legal: {
      leadingIcon: 'gavel',
      onClick: () => navigate(routes.legal),
      trailing: chevron,
    },
  };

  const search = fold(query.trim());
  const matches = (text: string) => matchesText(text, search);
  const shown = settings.filter((s) => visible.includes(s.id));
  const onScreen = shown.filter((s) => s.route === settingsRoute);
  // settings of this screen show their text, so they match anywhere in it
  const found = onScreen
    .filter((s) => !search || matches(t(s.label)))
    .map((s) => s.id);

  const ownRows = (section: Section, keepAll: boolean): Setting[] =>
    onScreen
      .filter((s) => s.section === section)
      .map((s) => ({ ...rows[s.id], title: t(s.label), 'data-setting': s.id }))
      .filter(
        (row) =>
          keepAll ||
          found.includes(row['data-setting']) ||
          (typeof row.desc === 'string' && matches(row.desc)),
      );
  // settings of other pages match at a word start: their text is not shown here
  const results = (section: Section): Setting[] =>
    shown
      .filter(
        (s) =>
          s.section === section &&
          s.route !== settingsRoute &&
          matchesWordStart(t(s.label), search),
      )
      .map((s) => ({
        title: t(s.label),
        desc: s.path.map((label) => t(label)).join(' › '),
        leadingIcon: 'tune',
        onClick: () => navigate(s.route, { state: { setting: s.id } }),
        trailing: chevron,
        'data-setting': s.id,
      }));

  // a match on a section header keeps all the rows of that section
  const visibleSections = sections
    .map((section) => {
      const title = t(`sections.${section}`);
      return {
        section,
        title,
        items: [
          ...ownRows(section, !search || matches(title)),
          ...results(section),
        ],
      };
    })
    .filter(({ items }) => items.length > 0);
  const accountRow =
    matches(t('sections.account')) ||
    onScreen.some((s) => s.section === 'account' && found.includes(s.id));
  const accountResults = results('account');
  const showAccount = accountRow || accountResults.length > 0;
  const showLogout = found.includes('logout');
  const showQuit = found.includes('quit');
  const noResults =
    !showAccount && visibleSections.length === 0 && !showLogout && !showQuit;

  return (
    <PageAnim className="flex h-full flex-col gap-4">
      <TextInput
        value={query}
        onChange={setQuery}
        placeholder={t('search.placeholder')}
        leftIcon="search"
        spellCheck={false}
        clearable
      />
      {showAccount && (
        <SettingsSection title={t('sections.account')}>
          {accountRow && <AccountSettingRow />}
          <SettingsGroup settings={accountResults} />
        </SettingsSection>
      )}
      {visibleSections.map(({ section, title, items }) => (
        <SettingsSection key={section} title={title}>
          <SettingsGroup settings={items} />
        </SettingsSection>
      ))}
      {noResults && (
        <p className="text-text-secondary px-5 text-sm select-none">
          {t('no-results-found.title', { ns: 'node-location' })}
        </p>
      )}
      {showLogout && (
        <SettingAnchor id="logout">
          <LogoutButton variant="grey" />
        </SettingAnchor>
      )}
      {showQuit && (
        <SettingAnchor id="quit">
          <Button variant="destructive" onClick={exit}>
            {t('quit')}
          </Button>
        </SettingAnchor>
      )}
      <InfoData />
    </PageAnim>
  );
}

function SettingsSection({
  title,
  children,
}: {
  title: string;
  children: ReactNode;
}) {
  return (
    <section className="flex flex-col gap-2">
      <h2 className="text-text-secondary px-5 text-sm select-none">{title}</h2>
      {children}
    </section>
  );
}

export default Settings;

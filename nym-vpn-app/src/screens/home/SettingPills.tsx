import { useLayoutEffect, useRef, useState } from 'react';
import clsx from 'clsx';
import { useTranslation } from 'react-i18next';
import { useShallow } from 'zustand/react/shallow';
import { type } from '@tauri-apps/plugin-os';
import { useAppStore } from '../../store';
import { useAnimatedNavigate } from '../../hooks/useAnimatedNavigate';
import { routes } from '../../router';
import type { MixnetTrafficConfig, MixnetTrafficDefaults } from '../../types';
import Pill from './Pill';

const os = type();

// saved tuning differs from the daemon defaults (null means "use the default")
export function isMixnetTuned(
  c: MixnetTrafficConfig,
  d: MixnetTrafficDefaults,
): boolean {
  return (
    (c.poissonParameterForLoopCoverStream ??
      d.defaultBackgroundTraffic.value) !== d.defaultBackgroundTraffic.value ||
    (c.averagePacketDelay ?? d.mixingDelay.defaultValue) !==
      d.mixingDelay.defaultValue ||
    (c.messageSendingAverageDelay ?? d.defaultContinuousTraffic.value) !==
      d.defaultContinuousTraffic.value ||
    c.disablePoissonRate !== d.disablePoissonRate ||
    c.disableBackgroundCoverTraffic
  );
}

// One pill per connection setting that is off its default; tap opens that setting.
function SettingPills() {
  const { t } = useTranslation('home');
  const navigate = useAnimatedNavigate();
  const s = useAppStore(
    useShallow((s) => ({
      connected: s.state === 'connected',
      vpnMode: s.vpnMode,
      bridgeMode: s.bridgeMode,
      transportPreference: s.transportPreference,
      bridgeTransports: s.backendFlags.bridgeTransports,
      mixnetTrafficConfig: s.mixnetTrafficConfig,
      mixnetTrafficDefaults: s.mixnetTrafficDefaults,
      splitTunnel: s.splitTunnel,
      geoExclusion: s.geoExclusion,
      customDnsEnabled: s.customDnsEnabled,
    })),
  );
  const boxRef = useRef<HTMLDivElement>(null);
  const [overflows, setOverflows] = useState(false);

  const pills: { key: string; label: string; value: string; to: string }[] = [];
  if (s.vpnMode === 'wg' && s.bridgeMode !== 'off') {
    pills.push({
      key: 'bridge',
      label: t('pills.bridge'),
      // the pinned transport only when it is in force (On), else the mode (Auto / On):
      // Auto uses a bridge only if the direct connection fails
      value:
        s.bridgeMode === 'on' && s.bridgeTransports && s.transportPreference
          ? t(
              `anti-censorship.transport-preference.options.${s.transportPreference}.label`,
              { ns: 'settings' },
            )
          : t(`anti-censorship.bridge-mode.options.${s.bridgeMode}.label`, {
              ns: 'settings',
            }),
      to: routes.antiCensorship,
    });
  }
  if (
    s.vpnMode === 'mixnet' &&
    isMixnetTuned(s.mixnetTrafficConfig, s.mixnetTrafficDefaults)
  ) {
    pills.push({
      key: 'tuning',
      label: t('pills.tuning'),
      value: t('pills.custom'),
      to: routes.mixnetTuning,
    });
  }
  // Linux has no split tunnel switch: apps are launched outside the tunnel one by one
  if (os === 'windows' && s.splitTunnel.enabled) {
    pills.push({
      key: 'split-tunnel',
      label: t('pills.split-tunnel'),
      value: t('pills.apps', { count: s.splitTunnel.apps.length }),
      to: routes.splitTunneling,
    });
  }
  if (s.geoExclusion.enabled) {
    pills.push({
      key: 'geo-exclusion',
      label: t('pills.excluded'),
      value: t('pills.regions', {
        count: s.geoExclusion.excludedCountries.length,
      }),
      to: routes.geoExclusion,
    });
  }
  if (s.customDnsEnabled) {
    pills.push({
      key: 'dns',
      label: t('pills.dns'),
      value: t('pills.custom'),
      to: routes.dns,
    });
  }

  // past two rows the box scrolls; fade its bottom edge while it does
  const count = pills.length;
  useLayoutEffect(() => {
    const box = boxRef.current;
    if (!box) return;
    const check = () => setOverflows(box.scrollHeight > box.clientHeight + 1);
    check();
    const observer = new ResizeObserver(check);
    observer.observe(box);
    return () => observer.disconnect();
  }, [count]);

  if (count === 0) {
    return null;
  }

  return (
    <div
      ref={boxRef}
      className={clsx(
        // connected: the status line slot above (min-h-8) stays empty, so tuck the pills up under the timer
        s.connected ? '-mt-4.5' : 'mt-1',
        'max-h-13.5 w-full overflow-y-auto overscroll-contain px-4',
        'scrollbar-none [&::-webkit-scrollbar]:hidden',
        overflows && 'mask-[linear-gradient(to_bottom,black_70%,transparent)]',
      )}
      data-testid="setting-pills"
    >
      <div className="flex flex-wrap justify-center gap-1.5">
        {pills.map((p) => (
          <Pill
            key={p.key}
            label={p.label}
            value={p.value}
            onClick={() => navigate(p.to)}
            testId={`setting-pill-${p.key}`}
          />
        ))}
      </div>
    </div>
  );
}

export default SettingPills;

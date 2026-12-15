import { motion } from 'motion/react';
import clsx from 'clsx';
import { invoke } from '@tauri-apps/api/core';
import { useTranslation } from 'react-i18next';
import { useShallow } from 'zustand/react/shallow';
import {
  GatewayAnonymousIcon,
  GatewayFastIcon,
} from '../../assets/icons/gateway-mode';
import {
  dispatch,
  useAppStore,
  useFetchGateways,
  useFetchRecents,
} from '../../store';
import { useToast } from '../../hooks';
import { GatewaysByCountry, SelectedNode, VpnMode } from '../../types';

const MODES = [
  { id: 'fast', Icon: GatewayFastIcon },
  { id: 'mixnet', Icon: GatewayAnonymousIcon },
] as const;

type Mode = (typeof MODES)[number]['id'];

// only a pinned gateway can be missing, and an empty list means it never loaded
const isPinnedMissing = (node: SelectedNode, list: GatewaysByCountry[]) =>
  typeof node === 'object' &&
  'gateway' in node &&
  list.length > 0 &&
  !list.some((c) => c.gateways.some((g) => g.id === node.gateway.id));

// a fetch already in flight makes fetchGateways return at once, so wait for it to finish
const whenIdle = (loading: 'mxEntryLoading' | 'mxExitLoading' | 'wgLoading') =>
  new Promise<void>((resolve) => {
    if (!useAppStore.getState()[loading]) return resolve();
    const unsubscribe = useAppStore.subscribe((s) => {
      if (!s[loading]) {
        unsubscribe();
        resolve();
      }
    });
  });

export const ModeToggle = () => {
  const { t } = useTranslation('home');
  const { add } = useToast();
  const fetchGateways = useFetchGateways();
  const fetchRecents = useFetchRecents();

  const { vpnMode } = useAppStore(
    useShallow((s) => ({
      vpnMode: s.vpnMode,
    })),
  );

  const selected: Mode = vpnMode === 'wg' ? 'fast' : 'mixnet';

  const applyVpnMode = async (mode: VpnMode): Promise<boolean> => {
    if (mode === vpnMode) return true;
    const toMixnet = mode === 'mixnet';
    const loaded = useAppStore.getState();
    const targets = toMixnet
      ? ([
          ['mx-entry', loaded.mxEntry, 'mxEntryLoading'],
          ['mx-exit', loaded.mxExit, 'mxExitLoading'],
        ] as const)
      : ([['wg', loaded.wg, 'wgLoading']] as const);
    await Promise.all(
      targets
        .filter(([, list]) => list.length === 0)
        .map(async ([kind, , loading]) => {
          await fetchGateways(kind);
          await whenIdle(loading);
        }),
    );
    const { entryNode, exitNode, mxEntry, mxExit, wg } = useAppStore.getState();
    if (
      isPinnedMissing(entryNode, toMixnet ? mxEntry : wg) ||
      isPinnedMissing(exitNode, toMixnet ? mxExit : wg)
    ) {
      add({
        id: 'vpn-mode-node-unavailable',
        title: t(
          toMixnet
            ? 'toggle-vpn-mode.node-unavailable-mixnet'
            : 'toggle-vpn-mode.node-unavailable-wg',
        ),
        type: 'warn',
      });
      return false;
    }
    try {
      await invoke('set_vpn_mode', { mode });
      dispatch({ type: 'set-vpn-mode', mode });
      if (toMixnet) {
        fetchGateways('mx-entry');
        fetchGateways('mx-exit');
      } else {
        fetchGateways('wg');
      }
      fetchRecents(mode);
      return true;
    } catch (error: unknown) {
      console.error(`failed to set vpn mode to [${mode}]`, error);
      add({
        id: 'vpn-mode-toggle-error',
        title: t('toggle-vpn-mode.error'),
        type: 'error',
      });
      return false;
    }
  };

  const handleSelect = async (mode: Mode) => {
    if (mode === selected) return;
    const vpnModeToSet = mode === 'fast' ? 'wg' : 'mixnet';
    await applyVpnMode(vpnModeToSet);
  };

  return (
    <div className="bg-surface-bg relative flex items-center gap-2 rounded-full p-0.5">
      {MODES.map((mode) => {
        const isSelected = selected === mode.id;
        return (
          <button
            key={mode.id}
            type="button"
            aria-pressed={isSelected}
            onClick={() => handleSelect(mode.id)}
            className={clsx(
              'relative flex flex-1 cursor-default items-center justify-center gap-1.5 rounded-full px-4.5 py-2.5 text-sm font-bold transition-colors',
              // light mode takes the darker forest green so the 14px label
              // reads at 4.5:1 on the pill; dark mode keeps the mint
              isSelected
                ? 'text-brand-primary-active dark:text-brand-primary'
                : 'text-text-secondary hover:bg-surface-elev',
            )}
          >
            {isSelected && (
              <motion.div
                layoutId="mode-toggle-pill"
                className="bg-surface-elev border-brand-primary absolute inset-0 rounded-full border"
                transition={{ duration: 0.3, ease: 'easeOut' }}
              />
            )}
            <mode.Icon className="z-10 h-4 w-auto" />
            <span className="z-10">{t(`mode-toggle.${mode.id}`)}</span>
          </button>
        );
      })}
    </div>
  );
};

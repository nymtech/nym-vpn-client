import clsx from 'clsx';
import { useTranslation } from 'react-i18next';
import { useAppStore } from '../../store';
import { TunnelData, TunnelState, isWireguardData } from '../../types';

// The exit gateway's public address: what websites see. Shared by everyone
// on that exit.

// "1.2.3.4:51820" -> "1.2.3.4", "[2001:db8::1]:51820" -> "2001:db8::1"
export function hostOf(endpoint: string): string {
  const v6 = /^\[([^\]]+)\](?::\d+)?$/.exec(endpoint);
  if (v6) return v6[1];
  const v4 = /^([^:]+):\d+$/.exec(endpoint);
  return v4 ? v4[1] : endpoint;
}

export function exitAddressOf(data: TunnelData): string | null {
  const ip = isWireguardData(data) ? hostOf(data.exit.endpoint) : data.exitIp;
  return ip.trim() ? ip : null;
}

// on the way to or from a tunnel the pill stays, with a dash for the address
const transitional: TunnelState[] = [
  'connecting',
  'disconnecting',
  'offline-auto-reconnect',
];

// Fixed pill at the top of home; its row is always reserved so the marker never moves.
function ExitAddress() {
  const state = useAppStore((s) => s.state);
  const tunnel = useAppStore((s) => s.tunnel);
  const { t } = useTranslation('home');

  const ip =
    state === 'connected' && tunnel ? exitAddressOf(tunnel.data) : null;
  const shown = ip !== null || transitional.includes(state);

  return (
    <div className="mt-3 flex h-6 shrink-0 justify-center px-4">
      {shown && (
        <div
          className="bg-surface-elev flex h-6 max-w-full min-w-0 cursor-default items-center gap-1.5 rounded-full px-2.5 text-[11px] leading-none select-text"
          data-testid="exit-address"
        >
          <span className="text-text-tertiary font-medium tracking-[0.3px] whitespace-nowrap">
            {t('exit-ip')}
          </span>
          <span
            className={clsx(
              'min-w-0 truncate font-mono tabular-nums',
              ip ? 'text-text-secondary' : 'text-text-tertiary',
            )}
          >
            {ip ?? '–'}
          </span>
        </div>
      )}
    </div>
  );
}

export default ExitAddress;

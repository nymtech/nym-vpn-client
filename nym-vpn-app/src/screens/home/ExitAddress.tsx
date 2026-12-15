import { useTranslation } from 'react-i18next';
import { useAppStore } from '../../store';
import { type TunnelData, isWireguardData } from '../../types';
import Pill from './Pill';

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

// Fixed pill at the top of home, shown only while connected; its row is always
// reserved so the marker never moves.
function ExitAddress() {
  const state = useAppStore((s) => s.state);
  const tunnel = useAppStore((s) => s.tunnel);
  const { t } = useTranslation('home');

  const ip =
    state === 'connected' && tunnel ? exitAddressOf(tunnel.data) : null;

  return (
    <div className="mt-3 flex h-6 shrink-0 justify-center px-4">
      {ip && <Pill label={t('exit-ip')} value={ip} testId="exit-address" />}
    </div>
  );
}

export default ExitAddress;

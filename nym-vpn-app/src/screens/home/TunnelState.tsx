import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { AnimatePresence, motion } from 'motion/react';
import clsx from 'clsx';
import { useShallow } from 'zustand/react/shallow';
import { dispatch, useAppStore } from '../../store';
import {
  useI18nAccountState,
  useI18nError,
  useI18nProgressMsg,
  useI18nTunnelError,
} from '../../hooks';
import { setToString } from '../../util';
import ConnectionTimer from './ConnectionTimer';
import SettingPills from './SettingPills';
import { RouteHint } from './RouteHint';
import { MarkerFace } from './marker/MarkerFace';
import { markerFromTunnel, markerMode } from './marker/markerState';

// ─── Geometry ────────────────────────────────────────────────────────────────
const SIZE = 180;
const CX = SIZE / 2;
const STROKE = 6;
const R_OUTER = SIZE * 0.42;
const R_MIDDLE = R_OUTER - 14;
const R_INNER = R_MIDDLE - 14;
const RADII = [R_OUTER, R_MIDDLE, R_INNER] as const;
const CIRCS = RADII.map((r) => 2 * Math.PI * r);

// Sphere sits inside the innermost ring with a small gap
const SPHERE_INSET = CX - (R_INNER - STROKE - 6);
const SPHERE_SIZE = SIZE - SPHERE_INSET * 2;

// ─── Colors ───────────────────────────────────────────────────────────────────
const TRACK = 'var(--nv-connection-arc-track)';
const FILL = 'var(--nv-brand-primary)';
const CONNECTING_CLR = 'var(--nv-connection-connecting)';
const ERROR_CLR = 'var(--nv-status-error)';

// Connected glow, two wide, faint strokes under each ring
// (stroke width x5 at 12%, x2.5 at 30%), breathing via .nv-marker-glow.
const GLOW_LAYERS = [
  { width: STROKE * 5, alpha: 0.12 },
  { width: STROKE * 2.5, alpha: 0.3 },
] as const;

// Delay (ms) before surfacing the transient `needs-relaxed-independence-criteria`
// error, so a quick auto-relax + reconnect (e.g. when switching servers while
// connected) doesn't flash the error UI for an error that resolves on its own.
const RELAXED_INDEPENDENCE_ERROR_DELAY = 1000;

type Phase =
  | 'disconnected'
  | 'connecting'
  | 'connected'
  | 'canceling'
  | 'error'
  | 'blocked';

// Error rings each lose a segment centred on 3 o'clock, so the state reads
// without colour. The SVG is rotated so 0 is 12 o'clock.
const ERROR_GAP = 0.1;
const ERROR_GAP_START = 0.25 + ERROR_GAP / 2;
// Blocked: the outer ring, in the error colour, with a gap that turns once
// every 4 s (track and fill together, so the gap stays open).
const BLOCKED_GAP = 0.15;
// Ring fill duration per step, as on iOS and Android.
const DVPN_FILL_MS = 800;
const MIXNET_FILL_MS = 1200;
const ROUTE_LANDED_MS = 3000;

// ─────────────────────────────────────────────────────────────────────────────

export function TunnelState() {
  const { state, connectingState, progressMessages, vpnMode } = useAppStore(
    useShallow((s) => ({
      state: s.state,
      connectingState: s.connectingState,
      progressMessages: s.progressMessages,
      vpnMode: s.vpnMode,
    })),
  );

  const tunnelError = useAppStore((s) => s.tunnelError);
  const accountState = useAppStore((s) => s.accountState);
  const accountError = useAppStore((s) => s.accountError);
  const error = useAppStore((s) => s.error);

  const { tE } = useI18nError();
  const { tTE } = useI18nTunnelError();
  const { t: tA } = useI18nAccountState();
  const { t: tP } = useI18nProgressMsg();
  const { t } = useTranslation('home');

  // ─── Derived booleans ─────────────────────────────────────────────────────
  const isAccountError =
    accountState === 'max-device-reached' ||
    accountState === 'no-subscription' ||
    accountState === 'bandwidth-exceeded' ||
    accountState === 'pending-subscription' ||
    accountState === 'status-not-active' ||
    accountState === 'error';

  // ─── Throttle the transient relaxed-independence error ────────────────────
  // While connected, switching servers can make the daemon briefly surface
  // `needs-relaxed-independence-criteria` before the watcher auto-relaxes and
  // reconnects. Delay surfacing it.
  const isRelaxedIndependenceError =
    state === 'error' && tunnelError === 'needs-relaxed-independence-criteria';

  const [showRelaxedIndependenceError, setShowRelaxedIndependenceError] =
    useState(false);
  useEffect(() => {
    if (!isRelaxedIndependenceError) {
      setShowRelaxedIndependenceError(false);
      return;
    }
    const id = setTimeout(
      () => setShowRelaxedIndependenceError(true),
      RELAXED_INDEPENDENCE_ERROR_DELAY,
    );
    return () => clearTimeout(id);
  }, [isRelaxedIndependenceError]);

  const suppressRelaxedIndependenceError =
    isRelaxedIndependenceError && !showRelaxedIndependenceError;

  const routeLanded = !!connectingState?.routeLanded;
  const routeLandedAt = connectingState?.routeLandedAt;
  useEffect(() => {
    if (state !== 'connected' || !routeLanded) return;
    const left = ROUTE_LANDED_MS - (Date.now() - (routeLandedAt ?? 0));
    if (left <= 0) {
      dispatch({ type: 'clear-route-landed' });
      return;
    }
    const id = setTimeout(() => dispatch({ type: 'clear-route-landed' }), left);
    return () => clearTimeout(id);
  }, [state, routeLanded, routeLandedAt]);

  // the marker model: blocked = offline mid-session (traffic held), and the
  // connecting step (1 to 6) that the rings draw
  const marker = markerFromTunnel(state, vpnMode, connectingState?.progress);
  const isBlocked = marker.state === 'blocked';
  const isError =
    !suppressRelaxedIndependenceError &&
    (state === 'error' || state === 'unknown');
  const isConnected = state === 'connected';
  const isConnecting = state === 'connecting';
  const isCanceling = state === 'disconnecting';

  const computedPhase: Phase = isError
    ? 'error'
    : isBlocked
      ? 'blocked'
      : isCanceling
        ? 'canceling'
        : isConnected
          ? 'connected'
          : isConnecting
            ? 'connecting'
            : 'disconnected';

  // While suppressing the transient error, keep showing the previous phase
  // (typically `connecting` during a server switch) so nothing flashes.
  const lastPhaseRef = useRef<Phase>('disconnected');
  const phase: Phase = suppressRelaxedIndependenceError
    ? lastPhaseRef.current
    : computedPhase;
  const hintShown =
    (phase === 'connecting' || (phase === 'connected' && routeLanded)) &&
    !!(connectingState?.route || connectingState?.routeLanded);
  useEffect(() => {
    if (!suppressRelaxedIndependenceError) {
      lastPhaseRef.current = computedPhase;
    }
  }, [suppressRelaxedIndependenceError, computedPhase]);

  // The mode toggle updates `vpnMode` at once, but the tunnel stays connected
  // in the previous mode for a moment before it reconnects. Hold the face on
  // the mode that is actually connected so the new mode's route does not play
  // over the old tunnel.
  const liveMode = markerMode(vpnMode);
  const [faceMode, setFaceMode] = useState(liveMode);
  if (phase !== 'connected' && phase !== 'canceling' && faceMode !== liveMode) {
    setFaceMode(liveMode);
  }

  // ─── Ring targets based on current progress ───────────────────────────────
  const progress = connectingState?.progress;

  const ringTargets = useMemo((): number[] => {
    if (phase === 'connected') return [0, 0, 0];
    if (phase === 'error') return [0, 0, 0];
    // only the outer ring, with a turning gap
    if (phase === 'blocked') return [0, CIRCS[1], CIRCS[2]];
    if (phase !== 'connecting') return [...CIRCS];
    // six steps over three rings: odd steps half-fill a ring, even seal it
    const step = marker.step ?? 1;
    const ring = Math.floor((step - 1) / 2);
    const half = step % 2 === 1;
    return CIRCS.map((C, i) => {
      if (i < ring) return 0;
      if (i === ring) return half ? C / 2 : 0;
      return C;
    });
  }, [phase, marker.step]);

  // ─── Freeze offsets when entering canceling ──────────────────────────────
  // Updated whenever we're NOT in canceling, so when that phase begins
  // the ref already holds the last "live" position.
  const frozenOffsetsRef = useRef<number[]>([...CIRCS]);
  useEffect(() => {
    if (!isCanceling) {
      frozenOffsetsRef.current = ringTargets;
    }
  }, [isCanceling, ringTargets]);

  const effectiveOffsets = isCanceling ? frozenOffsetsRef.current : ringTargets;

  // ─── Per-ring stroke appearance ───────────────────────────────────────────
  const strokeColor =
    phase === 'error' || phase === 'blocked'
      ? ERROR_CLR
      : phase === 'connecting'
        ? CONNECTING_CLR
        : FILL;
  // rings stay faded while they drain to empty after a disconnect, as on
  // Android, so they never flash back to full strength on the way out
  const isFaded = phase === 'canceling' || phase === 'disconnected';
  const strokeOpacity = isFaded
    ? 0.15
    : phase === 'error' || phase === 'blocked'
      ? 0.85
      : 1;

  // ring fill pace matches iOS and Android: slower in Mixnet mode
  const fillMs =
    markerMode(vpnMode) === 'mixnet' ? MIXNET_FILL_MS : DVPN_FILL_MS;

  // error snaps into place so every ring's gap appears at 3 o'clock at once
  const ringTransition =
    phase === 'canceling'
      ? 'stroke-opacity 600ms ease-in, stroke-dashoffset 0ms'
      : phase === 'error'
        ? 'stroke-dashoffset 0ms, stroke 200ms ease, stroke-opacity 200ms ease'
        : `stroke-dashoffset ${fillMs}ms cubic-bezier(.4,0,.2,1), stroke 200ms ease, stroke-opacity ${isFaded ? 600 : 200}ms ease${isFaded ? '-in' : ''}`;

  // ─── Label text ───────────────────────────────────────────────────────────
  const label = useMemo((): string | null => {
    if (phase === 'disconnected') return t('not-protected');

    if (phase === 'connecting') {
      const prog = progress ?? progressMessages[progressMessages.length - 1];
      return prog ? tP(prog) : null;
    }
    if (phase === 'canceling') return t('status.disconnecting');
    if (phase === 'blocked') return t('blocked');
    return null;
  }, [phase, progress, progressMessages, tP, t]);

  // ─── Error content ────────────────────────────────────────────────────────
  const getError = () => {
    if (tunnelError)
      return <p data-testid="tunnel-specific-error">{tTE(tunnelError)}</p>;
    if (isAccountError) {
      const msg = accountError ? tE(accountError.key) : tA(accountState);
      return <p data-testid="account-specific-error">{msg}</p>;
    }
    if (error) {
      return (
        <>
          <p data-testid="tunnel-error-key">
            {error.key ? tE(error.key) : error.message}
          </p>
          {error.data && (
            <p className="text-left" data-testid="tunnel-error-data">
              {setToString(error.data)}
            </p>
          )}
        </>
      );
    }
    return null;
  };

  return (
    <div className="inline-flex flex-col items-center justify-center gap-2 rounded-lg p-3.5">
      {/* Ring area */}
      <div style={{ position: 'relative', width: SIZE, height: SIZE }}>
        {/* SVG rings: rotated so arc starts at top (12 o'clock) */}
        <svg
          data-testid="connection-rings"
          width={SIZE}
          height={SIZE}
          viewBox={`0 0 ${SIZE} ${SIZE}`}
          // the outer ring's glow reaches past the box
          style={{
            transform: 'rotate(-90deg)',
            display: 'block',
            overflow: 'visible',
          }}
        >
          {/* Track circles (always-visible gray guides) */}
          {RADII.map((r, i) => (
            <circle
              key={`track-${i}`}
              cx={CX}
              cy={CX}
              r={r}
              fill="none"
              strokeWidth={STROKE}
              strokeLinecap="round"
              strokeDasharray={
                phase === 'error'
                  ? `${CIRCS[i] * (1 - ERROR_GAP)} ${CIRCS[i] * ERROR_GAP}`
                  : phase === 'blocked' && i === 0
                    ? `${CIRCS[i] * (1 - BLOCKED_GAP)} ${CIRCS[i] * BLOCKED_GAP}`
                    : undefined
              }
              strokeDashoffset={
                phase === 'error' ? -CIRCS[i] * ERROR_GAP_START : undefined
              }
              className={
                phase === 'blocked' && i === 0 ? 'nv-marker-orbit' : undefined
              }
              style={{ stroke: TRACK }}
            />
          ))}

          {/* Connected glow: always mounted and following each ring's fill, so
              it grows in with the fill; shown only while connected */}
          <g
            className={phase === 'connected' ? 'nv-marker-glow' : undefined}
            opacity={phase === 'connected' ? undefined : 0}
          >
            {RADII.flatMap((r, i) =>
              GLOW_LAYERS.map((g) => (
                <circle
                  key={`glow-${i}-${g.width}`}
                  cx={CX}
                  cy={CX}
                  r={r}
                  fill="none"
                  strokeWidth={g.width}
                  strokeDasharray={CIRCS[i]}
                  strokeDashoffset={effectiveOffsets[i]}
                  style={{
                    stroke: FILL,
                    strokeOpacity: g.alpha,
                    transition: ringTransition,
                  }}
                />
              )),
            )}
          </g>

          {/* Animated fill arcs */}
          {RADII.map((r, i) => (
            <circle
              key={`fill-${i}`}
              cx={CX}
              cy={CX}
              r={r}
              fill="none"
              strokeOpacity={strokeOpacity}
              strokeWidth={STROKE}
              strokeLinecap="round"
              strokeDasharray={
                phase === 'error'
                  ? `${CIRCS[i] * (1 - ERROR_GAP)} ${CIRCS[i] * ERROR_GAP}`
                  : phase === 'blocked' && i === 0
                    ? `${CIRCS[i] * (1 - BLOCKED_GAP)} ${CIRCS[i] * BLOCKED_GAP}`
                    : CIRCS[i]
              }
              strokeDashoffset={
                phase === 'error'
                  ? -CIRCS[i] * ERROR_GAP_START
                  : effectiveOffsets[i]
              }
              className={
                phase === 'blocked' && i === 0 ? 'nv-marker-orbit' : undefined
              }
              style={{ stroke: strokeColor, transition: ringTransition }}
            />
          ))}
        </svg>

        {/* Face: says the mode (two blocks for dVPN, the mix field for Mixnet) */}
        <div
          style={{
            position: 'absolute',
            inset: 0,
            display: 'grid',
            placeItems: 'center',
            pointerEvents: 'none',
          }}
        >
          <MarkerFace
            mode={faceMode}
            size={SPHERE_SIZE}
            lit={phase === 'connected'}
            playing={phase === 'connected'}
          />
        </div>
      </div>

      <div className="flex w-full flex-col items-center">
        <ConnectionTimer />
        {/* one polite live region, mounted before any change, so a new state is announced (the timer stays outside it) */}
        <div role="status" className="flex w-full flex-col items-center">
          <div className="relative min-h-8 w-full">
            <AnimatePresence mode="wait">
              {label !== null && (
                <motion.div
                  key={label}
                  data-testid="connection-status-text"
                  initial={{ opacity: 0, x: -12 }}
                  animate={{ opacity: 1, x: 0 }}
                  exit={{ opacity: 0, x: 12 }}
                  transition={{ duration: 0.2, ease: 'easeOut' }}
                  className={clsx(
                    'text-text-secondary flex items-center justify-center',
                    // connecting steps sit at the IP line's size, below the state words
                    phase === 'connecting' ? 'text-base' : 'text-lg',
                  )}
                >
                  {label}
                </motion.div>
              )}
            </AnimatePresence>
            {(phase === 'connecting' ||
              (phase === 'connected' && routeLanded)) && (
              <RouteHint
                route={connectingState?.route}
                landed={connectingState?.routeLanded}
              />
            )}
            {/* blocked: will reconnect once online; offline with no session: not protected, no internet */}
            {(phase === 'blocked' ||
              (phase === 'disconnected' && state === 'offline')) && (
              <p className="text-text-secondary text-center text-base">
                {state === 'offline'
                  ? t('offline-message')
                  : t('blocked-action')}
              </p>
            )}
            {phase === 'error' && (
              <div className="text-status-error text-center text-lg">
                {getError()}
              </div>
            )}
          </div>
        </div>
        {/* the route message takes the pills' place while it shows */}
        <div
          className={clsx(
            'transition-opacity duration-200',
            hintShown && 'pointer-events-none opacity-0',
          )}
          inert={hintShown}
        >
          <SettingPills />
        </div>
      </div>
    </div>
  );
}

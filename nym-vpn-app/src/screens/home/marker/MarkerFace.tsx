import { useEffect, useState } from 'react';
import type { MarkerMode } from './markerState';

// Marker v1.2c "Hops". The face says the mode. dVPN: solid entry and exit
// nodes between your device and the service (small rings). Mixnet: the three
// mix layers as a 3x3 field; the route's hops are solid, the unused ones
// hollow. While not protected nothing is lit: only hollow outlines.
// While connected one packet makes a 3 s round trip:
// - dVPN: device, entry, exit, service and back, hiding in each node for a
//   beat (the node swells)
// - Mixnet: out along the route and back on the same route; the route changes
//   only when the packet is home, crossfading over 450 ms
// A short trail follows the packet. It illustrates how the network works; it
// is not a traffic meter. Drawn in an 80 x 80 box, in the text color.

type Point = readonly [number, number];

const TRIP_MS = 3000;
const FRAME_MS = 1000 / 30; // 30 fps is smooth for a packet this small and spares the battery
const PACKET_R = 1.92;
// [time offset ms, opacity]: two fading dots behind the packet
const TRAIL_DVPN: readonly (readonly [number, number])[] = [
  [-70, 0.18],
  [-35, 0.4],
  [0, 1],
];
const TRAIL_MIX: readonly (readonly [number, number])[] = [
  [-90, 0.15],
  [-45, 0.38],
  [0, 1],
];

const easeS = (x: number) => 0.5 - 0.5 * Math.cos(Math.PI * x);

function bez(p0: Point, c: Point, p2: Point, u: number): Point {
  const v = 1 - u;
  return [
    v * v * p0[0] + 2 * v * u * c[0] + u * u * p2[0],
    v * v * p0[1] + 2 * v * u * c[1] + u * u * p2[1],
  ];
}

const bezPts = (p0: Point, c: Point, p2: Point): Point[] =>
  Array.from({ length: 17 }, (_, i) => bez(p0, c, p2, i / 16));

// point at fraction u of a polyline's length
function polyAt(pts: readonly Point[], u: number): Point {
  const lens = pts
    .slice(1)
    .map((p, i) => Math.hypot(p[0] - pts[i][0], p[1] - pts[i][1]));
  let r = u * lens.reduce((a, b) => a + b, 0);
  for (let i = 0; i < lens.length; i++) {
    if (r <= lens[i] || i === lens.length - 1) {
      const k = lens[i] ? Math.min(1, r / lens[i]) : 0;
      return [
        pts[i][0] + (pts[i + 1][0] - pts[i][0]) * k,
        pts[i][1] + (pts[i + 1][1] - pts[i][1]) * k,
      ];
    }
    r -= lens[i];
  }
  return pts[pts.length - 1];
}

// ─── dVPN ────────────────────────────────────────────────────────────────────

const DV = {
  D: [3, 40] as Point, // your device
  E: [21, 40] as Point, // entry
  X: [59, 40] as Point, // exit
  S: [77, 40] as Point, // the service
  r: 6,
};
type DvNode = 'D' | 'E' | 'X' | 'S';
type Leg = { ms: number; fly: readonly Point[] } | { ms: number; hold: DvNode };

// one round trip, sums to TRIP_MS: out on the upper lane, back on the lower
const DV_PLAN: readonly Leg[] = [
  { ms: 230, fly: [DV.D, DV.E] },
  { ms: 170, hold: 'E' },
  { ms: 560, fly: bezPts(DV.E, [40, 28.5], DV.X) },
  { ms: 170, hold: 'X' },
  { ms: 230, fly: [DV.X, DV.S] },
  { ms: 140, hold: 'S' },
  { ms: 230, fly: [DV.S, DV.X] },
  { ms: 170, hold: 'X' },
  { ms: 560, fly: bezPts(DV.X, [40, 51.5], DV.E) },
  { ms: 170, hold: 'E' },
  { ms: 230, fly: [DV.E, DV.D] },
  { ms: 140, hold: 'D' },
];

// where the packet is at time t; inside a node it is hidden, k runs 0..1 over the hold
function dvpnAt(t: number): { p: Point; at: DvNode | null; k: number } {
  let u = ((t % TRIP_MS) + TRIP_MS) % TRIP_MS;
  for (const leg of DV_PLAN) {
    if (u < leg.ms) {
      const k = u / leg.ms;
      return 'fly' in leg
        ? { p: polyAt(leg.fly, easeS(k)), at: null, k }
        : { p: DV[leg.hold], at: leg.hold, k };
    }
    u -= leg.ms;
  }
  return { p: DV.D, at: 'D', k: 1 };
}

function DvpnFace({ lit, t }: { lit: boolean; t: number | null }) {
  if (!lit) {
    return (
      <>
        <circle cx={DV.E[0]} cy={40} r={DV.r} fill="none" strokeWidth={1.6} />
        <circle cx={DV.X[0]} cy={40} r={DV.r} fill="none" strokeWidth={1.6} />
      </>
    );
  }
  const now = t === null ? null : dvpnAt(t);
  // the node the packet sits in swells, peaking mid-hold
  const swell = (n: DvNode) =>
    now?.at === n ? 0.75 * Math.sin(Math.PI * now.k) : 0;
  return (
    <>
      <path
        d="M5.2 40H21M59 40H74.8M21 40Q40 28.5 59 40M59 40Q40 51.5 21 40"
        fill="none"
        strokeOpacity={0.24}
        strokeWidth={1.12}
        strokeLinecap="round"
      />
      <circle
        cx={DV.D[0]}
        cy={40}
        r={2.2}
        fill="none"
        strokeOpacity={0.7}
        strokeWidth={1.1}
      />
      <circle
        cx={DV.S[0]}
        cy={40}
        r={2.2}
        fill="none"
        strokeOpacity={0.7}
        strokeWidth={1.1}
      />
      {t !== null &&
        TRAIL_DVPN.map(([dt, a]) => {
          const q = dvpnAt(t + dt);
          // hidden inside entry and exit; device and service are small enough to show it
          if (q.at === 'E' || q.at === 'X') return null;
          return <Packet key={dt} p={q.p} a={a} />;
        })}
      <circle cx={DV.E[0]} cy={40} r={DV.r + swell('E')} stroke="none" />
      <circle cx={DV.X[0]} cy={40} r={DV.r + swell('X')} stroke="none" />
    </>
  );
}

// ─── Mixnet ──────────────────────────────────────────────────────────────────

const MIX_ROUTES: readonly (readonly Point[])[] = [
  [
    [8, 40],
    [24, 22],
    [40, 58],
    [56, 22],
    [72, 40],
  ],
  [
    [8, 40],
    [24, 40],
    [40, 22],
    [56, 40],
    [72, 40],
  ],
  [
    [8, 40],
    [24, 58],
    [40, 22],
    [56, 58],
    [72, 40],
  ],
  [
    [8, 40],
    [24, 40],
    [40, 58],
    [56, 40],
    [72, 40],
  ],
];
const LAYER_X = [24, 40, 56];
const LAYER_Y = [22, 40, 58];
const MIX_NODE_R = 4.6;
const CROSSFADE_MS = 450;

function Hollow({ x, y }: { x: number; y: number }) {
  return <circle cx={x} cy={y} r={3.5} fill="none" strokeWidth={1.5} />;
}

function Route({ route, a }: { route: readonly Point[]; a: number }) {
  if (a <= 0.01) return null;
  return (
    <>
      <polyline
        points={route.map((p) => p.join(',')).join(' ')}
        fill="none"
        strokeOpacity={0.3 * a}
        strokeWidth={1.2}
      />
      {route.slice(1, -1).map(([x, y]) => (
        <circle
          key={`${x}-${y}`}
          cx={x}
          cy={y}
          r={MIX_NODE_R}
          fillOpacity={a}
          stroke="none"
        />
      ))}
    </>
  );
}

function MixnetFace({ lit, t }: { lit: boolean; t: number | null }) {
  const field = LAYER_X.flatMap((x) =>
    LAYER_Y.map((y) => <Hollow key={`${x}-${y}`} x={x} y={y} />),
  );
  if (!lit) {
    return (
      <>
        <Hollow x={8} y={40} />
        <Hollow x={72} y={40} />
        {field}
      </>
    );
  }
  // a new route each trip; it fades in while the previous one fades out
  const trip = t === null ? 0 : Math.floor(t / TRIP_MS);
  const cur = trip % MIX_ROUTES.length;
  const prev = (cur + MIX_ROUTES.length - 1) % MIX_ROUTES.length;
  const fade =
    t === null ? 1 : easeS(Math.min(1, (t % TRIP_MS) / CROSSFADE_MS));
  const route = MIX_ROUTES[cur];
  const back = [...route].reverse();
  const half = TRIP_MS / 2;
  // out over the first half of the trip, back over the second
  const packetAt = (tt: number) => {
    const v = ((tt % TRIP_MS) + TRIP_MS) % TRIP_MS;
    return v < half
      ? polyAt(route, easeS(v / half))
      : polyAt(back, easeS((v - half) / half));
  };
  return (
    <>
      {field}
      {trip > 0 && fade < 1 && <Route route={MIX_ROUTES[prev]} a={1 - fade} />}
      <Route route={route} a={fade} />
      {t !== null &&
        TRAIL_MIX.map(([dt, a]) =>
          // the trail never reaches back into the previous trip
          Math.floor((t + dt) / TRIP_MS) === trip ? (
            <Packet key={dt} p={packetAt(t + dt)} a={a} />
          ) : null,
        )}
      <circle cx={8} cy={40} r={MIX_NODE_R} stroke="none" />
      <circle cx={72} cy={40} r={MIX_NODE_R} stroke="none" />
    </>
  );
}

// ─── Shared ──────────────────────────────────────────────────────────────────

function Packet({ p, a }: { p: Point; a: number }) {
  return (
    <circle
      cx={p[0]}
      cy={p[1]}
      r={PACKET_R}
      fillOpacity={0.95 * a}
      stroke="none"
    />
  );
}

function usePrefersReducedMotion() {
  const [reduced, setReduced] = useState(
    () => window.matchMedia('(prefers-reduced-motion: reduce)').matches,
  );
  useEffect(() => {
    const mq = window.matchMedia('(prefers-reduced-motion: reduce)');
    const onChange = () => setReduced(mq.matches);
    mq.addEventListener('change', onChange);
    return () => mq.removeEventListener('change', onChange);
  }, []);
  return reduced;
}

// ms since playback started, at most 30 times a second; null while still.
// Animation frames stop while the window is hidden, so a hidden app draws nothing.
function useClock(running: boolean): number | null {
  const [t, setT] = useState<number | null>(null);
  useEffect(() => {
    if (!running) {
      setT(null);
      return;
    }
    let start: number | null = null;
    let last = -Infinity;
    let id = requestAnimationFrame(function frame(now) {
      start ??= now;
      if (now - last >= FRAME_MS) {
        last = now;
        setT(now - start);
      }
      id = requestAnimationFrame(frame);
    });
    return () => cancelAnimationFrame(id);
  }, [running]);
  return t;
}

export function MarkerFace({
  mode,
  size,
  lit,
  playing,
}: {
  mode: MarkerMode;
  size: number;
  // false while not protected: only hollow outlines, no packet
  lit: boolean;
  // true while connected: the packet makes its round trips
  playing: boolean;
}) {
  const reduced = usePrefersReducedMotion();
  const play = lit && playing && !reduced;
  const t = useClock(play);
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 80 80"
      aria-hidden="true"
      // unlit: the ring tracks' grey, so the face sits back with the rings
      className={lit ? 'text-text-primary' : undefined}
      style={lit ? undefined : { color: 'var(--nv-connection-arc-track)' }}
      fill="currentColor"
      stroke="currentColor"
      data-testid={`marker-face-${mode}`}
      data-lit={lit}
      data-playing={play}
    >
      {mode === 'mixnet' ? (
        <MixnetFace lit={lit} t={t} />
      ) : (
        <DvpnFace lit={lit} t={t} />
      )}
    </svg>
  );
}

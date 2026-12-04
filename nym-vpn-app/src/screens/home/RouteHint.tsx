import { useTranslation } from 'react-i18next';
import { ConnectingRoute } from '../../types';

const NODES = [
  { cx: 6, cy: 7 },
  { cx: 26, cy: 7 },
  { cx: 16, cy: 22 },
];

// three nodes: solid links down to the bottom one, a dotted link between the top two
function RouteGlyph() {
  return (
    <svg
      width="32"
      height="28"
      viewBox="0 0 32 28"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.75"
      strokeLinecap="round"
      aria-hidden="true"
      className="text-(--nv-connection-connecting)"
    >
      <path d="M7.6 9.8L14.4 19.2M24.4 9.8L17.6 19.2" opacity="0.6" />
      <path d="M10 7h12" strokeDasharray="0.1 4" strokeWidth="2.5" />
      {NODES.map((n, i) => (
        <circle
          key={i}
          {...n}
          r="3"
          className="nv-route-node"
          style={{ animationDelay: `${i * 0.4}s` }}
        />
      ))}
    </svg>
  );
}

function LandedGlyph() {
  return (
    <svg
      width="32"
      height="28"
      viewBox="0 0 32 28"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.75"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      className="text-status-success nv-route-landed"
    >
      <circle cx="16" cy="14" r="11" />
      <path d="M11 14.3l3.6 3.6 6.4-7" />
    </svg>
  );
}

type Props = { route?: ConnectingRoute | null; landed?: boolean };

// out of flow under the status text, so the ring and the button stay where they are
export function RouteHint({ route, landed }: Props) {
  const { t } = useTranslation('home');
  const key = landed ? 'landed' : route;
  const shown = key && key !== 'main' ? key : null;

  return (
    <div className="pointer-events-none absolute top-full left-0 flex w-full flex-col items-center pt-2">
      {shown && (
        <div
          data-testid="connecting-route"
          className="flex flex-col items-center gap-1.5"
        >
          {landed ? <LandedGlyph /> : <RouteGlyph />}
          <p
            key={shown}
            className="nv-route-caption text-text-secondary max-w-[200px] text-center text-sm"
          >
            {t(`connecting-route.${shown}`)}
          </p>
        </div>
      )}
    </div>
  );
}

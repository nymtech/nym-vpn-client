import clsx from 'clsx';

type PillProps = {
  label: string;
  value: string;
  // value not known yet: shown in the label's quieter color
  dim?: boolean;
  onClick?: () => void;
  testId?: string;
};

// Home pill: a small label and its value; a button when it leads somewhere.
function Pill({ label, value, dim, onClick, testId }: PillProps) {
  const className = clsx(
    'group bg-surface-elev flex h-6 max-w-full min-w-0 items-center rounded-full px-2.5 text-xs',
    onClick
      ? 'focus-visible:ring-brand-primary cursor-pointer outline-none focus-visible:ring-2'
      : 'cursor-default select-text',
  );
  const content = (
    <span className="flex min-w-0 items-baseline gap-1.5">
      <span
        className={clsx(
          'text-text-tertiary font-medium tracking-[0.3px] whitespace-nowrap',
          onClick && 'group-hover:text-text-primary',
        )}
      >
        {label}
      </span>
      <span
        className={clsx(
          'min-w-0 truncate font-mono tabular-nums',
          dim ? 'text-text-tertiary' : 'text-text-secondary',
          onClick && 'group-hover:text-text-primary',
        )}
      >
        {value}
      </span>
    </span>
  );

  return onClick ? (
    <button
      type="button"
      className={className}
      onClick={onClick}
      data-testid={testId}
    >
      {content}
    </button>
  ) : (
    <div className={className} data-testid={testId}>
      {content}
    </div>
  );
}

export default Pill;

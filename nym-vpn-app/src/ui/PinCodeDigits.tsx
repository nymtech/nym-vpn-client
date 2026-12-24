type PinCodeDigitsProps = {
  code: string;
  // read out instead of the digits and the dots between them
  label?: string;
};

function PinCodeDigits({ code, label }: PinCodeDigitsProps) {
  const digits = code.split('');
  return (
    <div
      className="flex items-center justify-center gap-1"
      role={label ? 'img' : undefined}
      aria-label={label}
    >
      {digits.map((digit, i) => (
        <div key={i} className="flex items-center gap-2 font-mono">
          <span className="text-3xl font-bold text-black dark:text-white">
            {digit}
          </span>
          {i < digits.length - 1 && (
            <span className="text-brand-primary text-3xl leading-none">·</span>
          )}
        </div>
      ))}
    </div>
  );
}

export default PinCodeDigits;

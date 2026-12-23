import { ReactNode, useEffect, useState } from 'react';
import { DialogTitle } from '@headlessui/react';
import { QRCodeSVG } from 'qrcode.react';
import { useTranslation } from 'react-i18next';
import dayjs from 'dayjs';
import { Button, Dialog, MsIcon, PinCodeDigits, Spinner } from '../../../ui';
import { usePairDevice } from './usePairDevice';

// an estimate for the countdown, the daemon tells when the code really expires
const CodeLifetime = 5 * 60_000; // 5min

function Countdown({ onEnd }: { onEnd: () => void }) {
  const { t } = useTranslation('account');
  const [expiresAt] = useState(() => Date.now() + CodeLifetime);
  const [remaining, setRemaining] = useState(CodeLifetime);

  useEffect(() => {
    const interval = setInterval(() => {
      const left = Math.max(0, expiresAt - Date.now());
      setRemaining(left);
      if (left === 0) onEnd();
    }, 1000);
    return () => clearInterval(interval);
  }, [expiresAt, onEnd]);

  return (
    <p role="timer" className="text-text-secondary tabular-nums">
      {t('pair-device.expires-in', {
        time: dayjs.duration(remaining).format('m:ss'),
      })}
    </p>
  );
}

function Status({ title, body }: { title?: string; body?: string }) {
  return (
    <div role="status" className="flex flex-col gap-2 text-center">
      {title && <p className="text-text-primary text-lg">{title}</p>}
      {body && <p className="text-text-secondary">{body}</p>}
    </div>
  );
}

function PairDevice() {
  const { t } = useTranslation('account');
  const { t: tCommon } = useTranslation('common');
  const { open, state, start, confirm, close, expire } = usePairDevice();

  let title: string | undefined;
  let body: string | undefined;
  let content: ReactNode;
  // the keys keep a focused Cancel from turning into the button that shares
  // the account
  let buttons: ReactNode = (
    <Button key="cancel" variant="outlined" onClick={close}>
      {tCommon('cancel')}
    </Button>
  );

  switch (state.step) {
    case 'starting':
      title = t('pair-device.starting');
      content = <Spinner />;
      break;
    case 'show-code':
      body = t('pair-device.instructions');
      content = (
        <>
          <QRCodeSVG
            value={state.url}
            title={t('pair-device.qr-code')}
            level="M"
            marginSize={4}
            className="h-auto w-full max-w-60 rounded-xl"
          />
          <Countdown onEnd={expire} />
        </>
      );
      break;
    case 'confirm':
    case 'sharing': {
      const { pin, step } = state;
      const sharing = step === 'sharing';
      title = sharing
        ? t('pair-device.sharing')
        : t('pair-device.confirm.title');
      body = sharing ? undefined : t('pair-device.confirm.body');
      content = (
        <PinCodeDigits
          code={pin}
          label={t('pair-device.confirm.pin', { pin: pin.split('').join(' ') })}
        />
      );
      buttons = (
        <>
          <Button key="match" loading={sharing} onClick={() => confirm(pin)}>
            {t('pair-device.confirm.match')}
          </Button>
          <Button
            key="no-match"
            variant="outlined"
            disabled={sharing}
            onClick={close}
          >
            {t('pair-device.confirm.no-match')}
          </Button>
        </>
      );
      break;
    }
    case 'done':
      title = t('pair-device.done.title');
      body = t('pair-device.done.body');
      buttons = (
        <Button key="done" onClick={close}>
          {t('pair-device.done.button')}
        </Button>
      );
      break;
    default:
      title = t(`pair-device.${state.step}`);
      buttons = (
        <>
          <Button key="retry" onClick={start}>
            {state.step === 'expired'
              ? t('pair-device.new-code')
              : t('pair-device.try-again')}
          </Button>
          <Button key="close" variant="outlined" onClick={close}>
            {tCommon('close')}
          </Button>
        </>
      );
  }

  // a stray click or Escape would end the session the other device is joining
  const isLive = ['show-code', 'confirm', 'sharing'].includes(state.step);

  return (
    <>
      <Button variant="outlined" onClick={start}>
        {t('pair-device.button')}
      </Button>
      <Dialog
        open={open}
        className="w-full"
        onClose={() => {
          if (!isLive) close();
        }}
      >
        <div className="flex flex-col items-center gap-6">
          <div className="flex flex-col items-center gap-3">
            <div className="bg-brand-primary/10 border-brand-primary flex items-center justify-center rounded-xl border p-3">
              <MsIcon
                icon="qr_code_2"
                className="text-brand-primary leading-none"
              />
            </div>
            <DialogTitle
              as="h3"
              className="text-text-primary text-center text-xl"
            >
              {t('pair-device.title')}
            </DialogTitle>
          </div>
          <Status title={title} body={body} />
          {content}
          <div className="flex w-full flex-col gap-2">{buttons}</div>
        </div>
      </Dialog>
    </>
  );
}

export default PairDevice;

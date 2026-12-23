import { DialogTitle } from '@headlessui/react';
import { useTranslation } from 'react-i18next';
import { openUrl } from '@tauri-apps/plugin-opener';
import { useClipboard } from '../../hooks';
import { Button, ButtonIcon, Dialog, MsIcon, PinCodeDigits } from '../../ui';

export function PincodeDialog({
  code,
  url,
  open,
  setOpen,
}: {
  code: string;
  url: string;
  open: boolean;
  setOpen: (open: boolean) => void;
}) {
  const { t } = useTranslation('account');
  const { copy } = useClipboard();

  const handleClick = async () => {
    await copy(code);
    openUrl(url);
  };

  return (
    <Dialog open={open} onClose={() => setOpen(false)}>
      <div className="flex flex-col items-center gap-6">
        <ButtonIcon
          className="self-end"
          color="chalk"
          icon="close"
          onClick={() => setOpen(false)}
        />

        <div className="flex flex-col items-center gap-3">
          <div className="bg-brand-primary/10 border-brand-primary flex items-center justify-center rounded-xl border p-3">
            <MsIcon icon="lock" className="text-brand-primary leading-none" />
          </div>
          <DialogTitle
            as="h3"
            className="text-text-primary w-full truncate text-center text-xl"
          >
            {t('autologin.title')}
          </DialogTitle>
          <p className="text-surface-bg text-center text-lg dark:text-white">
            {t('autologin.description')}
          </p>
        </div>

        <PinCodeDigits code={code} />

        <Button onClick={handleClick} variant="primary">
          <MsIcon icon="content_copy" className="text-xl" />
          <span>{t('autologin.copy-code')}</span>
        </Button>
      </div>
    </Dialog>
  );
}

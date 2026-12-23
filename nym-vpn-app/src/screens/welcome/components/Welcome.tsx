import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { RedeemCodeDialog } from '../../../components';
import { useAppStore } from '../../../store';
import { Button } from '../../../ui';

type Props = {
  onSignup: () => void;
  onLogin: () => void;
};

export function Welcome({ onSignup, onLogin }: Props) {
  const { t } = useTranslation('login');
  const daemonStatus = useAppStore((s) => s.daemonStatus);
  const [redeemOpen, setRedeemOpen] = useState(false);
  return (
    <div className="flex h-full flex-col items-center justify-between gap-6">
      <div className="flex flex-col items-center gap-2">
        <h1 className="text-text-primary text-2xl font-medium tracking-tight">
          {t('welcome.title')}
        </h1>
        <p className="text-text-tertiary w-[281px] text-center text-sm">
          {t('welcome.description')}
        </p>
      </div>
      <div className="flex w-full flex-col gap-3">
        <Button onClick={onSignup}>{t('welcome.signup-button')}</Button>
        <Button onClick={onLogin}>{t('welcome.login-button')}</Button>
        <Button
          variant="outlined"
          onClick={() => setRedeemOpen(true)}
          disabled={daemonStatus === 'down'}
        >
          {t('redeem-code.title', { ns: 'account' })}
        </Button>
        <p className="text-text-tertiary text-center text-xs leading-5">
          {t('welcome.terms-of-service')}
        </p>
      </div>
      <RedeemCodeDialog
        isOpen={redeemOpen}
        onClose={() => setRedeemOpen(false)}
      />
    </div>
  );
}

import { SyntheticEvent, useState } from 'react';
import { DialogTitle, Field, Label } from '@headlessui/react';
import { invoke } from '@tauri-apps/api/core';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import clsx from 'clsx';
import { Button, Dialog, MsIcon, Switch, TextInput } from '../../ui';
import { CCache } from '../../cache';
import { useI18nError, useToast } from '../../hooks';
import { routes } from '../../router';
import { dispatch, useAppStore } from '../../store';
import { BackendError, TAccountMode } from '../../types';

type Props = {
  isOpen: boolean;
  onClose: () => void;
};

function RedeemCodeDialog({ isOpen, onClose }: Props) {
  const [code, setCode] = useState('');
  const [connectAfter, setConnectAfter] = useState(true);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');

  const technicalOptinSeen = useAppStore((s) => s.technicalOptinSeen);
  const navigate = useNavigate();
  const { t } = useTranslation('account');
  const { tE } = useI18nError();
  const { add } = useToast();

  const canSubmit = !loading && code.trim() !== '';

  const onCodeChange = (value: string) => {
    setCode(value);
    setError('');
  };

  const handleClose = () => {
    // a redeem in flight can't be cancelled
    if (loading) return;
    onCodeChange('');
    onClose();
  };

  const redeem = async () => {
    try {
      await invoke('redeem_code', { code });
      return true;
    } catch (e: unknown) {
      console.error('[redeem code] error', e);
      const { key } = e as BackendError;
      setError(
        key === 'internal' || key === 'vpnd-client'
          ? t('redeem-code.failed')
          : tE(key),
      );
      return false;
    }
  };

  // redeeming while logged out creates an account, so this also completes a login
  const refreshAccount = async () => {
    dispatch({ type: 'set-account', stored: true });
    dispatch({ type: 'reset-error' });
    try {
      const mode = await invoke<TAccountMode>('get_account_mode');
      dispatch({ type: 'set-account-mode', mode });
      await CCache.del('cache-account-id');
      await CCache.del('cache-device-id');
    } catch (e: unknown) {
      console.warn('[redeem code] failed to refresh account data', e);
    }
  };

  const handleSubmit = async (event: SyntheticEvent) => {
    event.preventDefault();
    if (!canSubmit) return;

    setLoading(true);
    setError('');
    if (await redeem()) {
      dispatch({ type: 'set-connect-when-ready', enabled: connectAfter });
      await refreshAccount();
      add({ title: t('redeem-code.activated'), type: 'success' });
      navigate(technicalOptinSeen ? routes.root : routes.technicalOptin);
    }
    setLoading(false);
  };

  return (
    <Dialog
      open={isOpen}
      onClose={handleClose}
      className="w-full"
      data-testid="redeem-code-dialog"
    >
      <form onSubmit={handleSubmit} className="flex flex-col gap-4">
        <div className="flex flex-col items-center gap-4">
          <MsIcon icon="redeem" className="text-text-primary" />
          <DialogTitle
            as="h3"
            className="text-text-primary text-center text-xl"
          >
            {t('redeem-code.title')}
          </DialogTitle>
        </div>
        <p className="text-text-secondary text-center">
          {t('redeem-code.description')}
        </p>
        <div className="flex flex-col gap-2">
          <TextInput
            value={code}
            onChange={onCodeChange}
            placeholder={t('redeem-code.placeholder')}
            spellCheck={false}
            autoFocus
            disabled={loading}
            className={clsx('sentry-ignore', error && 'border-status-error!')}
          />
          {error && (
            <p role="alert" className="text-status-error text-sm">
              {error}
            </p>
          )}
        </div>
        <Field
          disabled={loading}
          className="flex items-center justify-between gap-4"
        >
          <Label className="text-text-primary">
            {t('redeem-code.connect-after')}
          </Label>
          <Switch checked={connectAfter} onChange={setConnectAfter} />
        </Field>
        <div className="mt-2 flex flex-col gap-2">
          <Button type="submit" disabled={!canSubmit} loading={loading}>
            {t('redeem-code.submit')}
          </Button>
          <Button onClick={handleClose} variant="outlined" disabled={loading}>
            {t('cancel', { ns: 'common' })}
          </Button>
        </div>
      </form>
    </Dialog>
  );
}

export default RedeemCodeDialog;

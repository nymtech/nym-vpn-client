import { useNavigate } from 'react-router';
import { useTranslation } from 'react-i18next';
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useState } from 'react';
import { dispatch, useMainState } from '../../../store';
import { Button, MsIcon } from '../../../ui';
import { routes } from '../../../router';
import { RedeemCodeDialog } from '../../../components';
import SettingsGroup, { Setting } from '../SettingsGroup';
import { AccountDescription } from './AccountDescription';

function AccountSettingRow() {
  const { daemonStatus, account, accountState, accountSyncing } =
    useMainState();

  const navigate = useNavigate();
  const { t } = useTranslation('settings');
  const [redeemOpen, setRedeemOpen] = useState(false);
  const needAPlan = account && accountState === 'no-subscription';

  useEffect(() => {
    const checkAccount = async () => {
      try {
        const stored = await invoke<boolean | undefined>('is_account_stored');
        dispatch({ type: 'set-account', stored: stored || false });
      } catch {}
    };

    if (daemonStatus !== 'down') {
      checkAccount();
    }
  }, [daemonStatus]);

  const chevron = <MsIcon icon="chevron_right" className="text-text-primary" />;
  // shown logged out too, as redeeming then creates an account
  const redeemSetting: Setting = {
    title: t('redeem-code.title', { ns: 'account' }),
    leadingIcon: 'redeem',
    onClick: () => setRedeemOpen(true),
    trailing: chevron,
    disabled: daemonStatus === 'down',
  };
  const redeemDialog = (
    <RedeemCodeDialog
      isOpen={redeemOpen}
      onClose={() => setRedeemOpen(false)}
    />
  );

  if (!account) {
    return (
      <>
        <Button
          onClick={() => navigate(routes.onboarding)}
          disabled={daemonStatus === 'down'}
        >
          {t('account.get-started')}
        </Button>
        <SettingsGroup settings={[redeemSetting]} />
        {redeemDialog}
      </>
    );
  }

  return (
    <>
      {needAPlan && (
        <Button
          onClick={() => navigate(routes.selectPlan)}
          disabled={daemonStatus === 'down' || accountSyncing}
          variant="primary"
        >
          {t('account.choose-plan')}
        </Button>
      )}
      <SettingsGroup
        settings={[
          {
            title: t('account.your-account'),
            desc: <AccountDescription />,
            leadingIcon: 'person',
            onClick: () => navigate(routes.accountSettings),
            trailing: chevron,
          },
          redeemSetting,
        ]}
      />
      {redeemDialog}
    </>
  );
}

export default AccountSettingRow;

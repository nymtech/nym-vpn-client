import { useNavigate } from 'react-router';
import { useTranslation } from 'react-i18next';
import { invoke } from '@tauri-apps/api/core';
import { useEffect } from 'react';
import { dispatch, useMainState } from '../../../store';
import { Button, MsIcon } from '../../../ui';
import { routes } from '../../../router';
import SettingAnchor from '../SettingAnchor';
import SettingsGroup from '../SettingsGroup';
import { AccountDescription } from './AccountDescription';

function AccountSettingRow() {
  const { daemonStatus, accountSyncing } = useMainState();

  const navigate = useNavigate();
  const { t } = useTranslation('settings');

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

  return (
    <>
      <SettingAnchor id="account.get-started">
        <Button
          onClick={() => navigate(routes.onboarding)}
          disabled={daemonStatus === 'down'}
        >
          {t('account.get-started')}
        </Button>
      </SettingAnchor>
      <SettingAnchor id="account.choose-plan">
        <Button
          onClick={() => navigate(routes.selectPlan)}
          disabled={daemonStatus === 'down' || accountSyncing}
          variant="primary"
        >
          {t('account.choose-plan')}
        </Button>
      </SettingAnchor>
      <SettingsGroup
        settings={[
          {
            title: t('account.your-account'),
            desc: <AccountDescription />,
            leadingIcon: 'person',
            onClick: () => navigate(routes.accountSettings),
            trailing: (
              <MsIcon icon="chevron_right" className="text-text-primary" />
            ),
            'data-setting': 'account',
          },
        ]}
      />
    </>
  );
}

export default AccountSettingRow;

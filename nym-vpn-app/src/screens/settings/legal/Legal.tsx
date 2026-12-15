import { openUrl } from '@tauri-apps/plugin-opener';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import { PrivacyPolicyUrl, ToSUrl } from '../../../constants';
import { routes } from '../../../router';
import { PageAnim } from '../../../ui';
import SettingsGroup from '../SettingsGroup';

function Legal() {
  const { t } = useTranslation('settings');

  const navigate = useNavigate();

  return (
    <PageAnim className="mt-2 flex h-full flex-col gap-6">
      <SettingsGroup
        settings={[
          {
            title: t('legal.tos'),
            onClick: () => {
              openUrl(ToSUrl);
            },
            trailingIcon: 'open_in_new',
            'data-setting': 'legal.tos',
          },
          {
            title: t('legal.policy'),
            onClick: () => {
              openUrl(PrivacyPolicyUrl);
            },
            trailingIcon: 'open_in_new',
            'data-setting': 'legal.policy',
          },
        ]}
      />
      <SettingsGroup
        settings={[
          {
            title: t('legal.licenses-rust'),
            onClick: () => {
              navigate(routes.licensesRust);
            },
            trailingIcon: 'arrow_right',
            'data-setting': 'legal.licenses-rust',
          },
          {
            title: t('legal.licenses-js'),
            onClick: () => {
              navigate(routes.licensesJs);
            },
            trailingIcon: 'arrow_right',
            'data-setting': 'legal.licenses-js',
          },
        ]}
      />
    </PageAnim>
  );
}

export default Legal;

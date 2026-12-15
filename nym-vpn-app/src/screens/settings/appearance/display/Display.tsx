import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { useSystemTheme } from '../../../../state';
import { ThemeMode } from '../../../../types';
import { PageAnim, RadioGroup, RadioGroupOption } from '../../../../ui';
import { useMainState } from '../../../../store';
import SettingAnchor, { anchor, useSearchTarget } from '../../SettingAnchor';
import UiScaler from './UiScaler';

function Display() {
  const state = useMainState();
  const { t } = useTranslation('display');

  const { handleThemeChange } = useSystemTheme();
  const target = useSearchTarget();

  const options = useMemo<RadioGroupOption<ThemeMode>[]>(() => {
    return [
      {
        key: 'system',
        label: t('options.system'),
        desc: t('system-desc'),
        attributes: anchor('appearance.theme.system', target),
      },
      {
        key: 'light',
        label: t('options.light'),
        className: 'min-h-11',
        attributes: anchor('appearance.theme.light', target),
      },
      {
        key: 'dark',
        label: t('options.dark'),
        className: 'min-h-11',
        attributes: anchor('appearance.theme.dark', target),
      },
    ];
  }, [t, target]);

  return (
    <PageAnim
      className="flex h-full flex-col gap-6 py-6"
      data-testid="display-page"
    >
      <RadioGroup
        defaultValue={state.themeMode}
        options={options}
        onChange={(mode) => handleThemeChange(mode)}
        rootLabel={t('theme-section-title')}
        data-testid="theme-radio-group"
      />
      {/* -m-2 p-2: room for the search highlight around the title */}
      <SettingAnchor
        id="appearance.zoom"
        className="-m-2 mt-1 flex flex-col gap-6 rounded-lg p-2"
      >
        <div
          className="cursor-default text-base font-medium"
          data-testid="zoom-section-title"
        >
          {t('zoom-section-title')}
        </div>
        <UiScaler />
      </SettingAnchor>
    </PageAnim>
  );
}

export default Display;

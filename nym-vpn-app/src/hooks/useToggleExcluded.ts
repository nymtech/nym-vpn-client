import { useCallback } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { useTranslation } from 'react-i18next';
import { GatewaySelector } from '../types';
import { useExcludedStore } from '../store/excludedState';
import useToast from './useToast';

// Exclude a gateway, country or region from gateway selection, or allow it again.
function useToggleExcluded() {
  const addExcluded = useExcludedStore((s) => s.add);
  const removeExcluded = useExcludedStore((s) => s.remove);
  const { add: addToast } = useToast();
  const { t } = useTranslation('node-location');

  return useCallback(
    async (selector: GatewaySelector, isExcluded: boolean) => {
      if (isExcluded) {
        removeExcluded(selector);
      } else {
        addExcluded(selector);
      }

      try {
        await invoke(
          isExcluded
            ? 'remove_excluded_gateway_selector'
            : 'add_excluded_gateway_selector',
          {
            selector,
          },
        );
      } catch (error: unknown) {
        console.error('failed to update exclusion', error);
        if (isExcluded) {
          addExcluded(selector);
        } else {
          removeExcluded(selector);
        }
        addToast({
          id: 'excluded-error',
          title: t('excluded.error'),
          type: 'error',
        });
      }
    },
    [addExcluded, removeExcluded, addToast, t],
  );
}

export default useToggleExcluded;

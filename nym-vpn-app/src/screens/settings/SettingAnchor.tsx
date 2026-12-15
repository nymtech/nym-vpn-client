import { ReactNode } from 'react';
import { NavigationType, useLocation, useNavigationType } from 'react-router';
import { useShallow } from 'zustand/react/shallow';
import { useAppStore } from '../../store';
import { SettingId, visibleSettings } from './settingsIndex';

export const useVisibleSettings = () =>
  useAppStore(useShallow(visibleSettings));

// the setting a search result opened this page for
export const useSearchTarget = () => {
  const state = useLocation().state as { setting?: SettingId } | null;
  // Back restores the state of the page it returns to, not the result
  return useNavigationType() === NavigationType.Pop
    ? undefined
    : state?.setting;
};

const scrollTo = (element: HTMLElement | null) =>
  element?.scrollIntoView({ behavior: 'instant', block: 'center' });

// marks the element showing a setting; the one search opened scrolls into view
export const anchor = (id: SettingId, target?: SettingId) =>
  id === target
    ? { 'data-setting': id, 'data-search-target': true, ref: scrollTo }
    : { 'data-setting': id };

type Props = {
  id: SettingId;
  className?: string;
  children: ReactNode;
};

// renders its children only while the index says the setting is visible
function SettingAnchor({ id, className, children }: Props) {
  const visible = useVisibleSettings().includes(id);
  const target = useSearchTarget();

  return (
    visible && (
      <div className={className} {...anchor(id, target)}>
        {children}
      </div>
    )
  );
}

export default SettingAnchor;

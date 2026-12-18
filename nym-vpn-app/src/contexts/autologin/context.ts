import { createContext, use } from 'react';
import { DeeplinkKind } from '../../types/tauri';

export type AutologinKind = Extract<
  DeeplinkKind,
  'autologinRenew' | 'autologinView'
>;

export type AutologinContextType = {
  // false when the deep link could not be fetched (an error toast is shown)
  autologin: (kind: AutologinKind) => Promise<boolean>;
  closeDialog: () => void;
};

const initialState: AutologinContextType = {
  autologin: async () => Promise.resolve(false),
  closeDialog: () => {
    /* SCARECROW */
  },
};

export const AutologinContext =
  createContext<AutologinContextType>(initialState);

export function useAutologin() {
  return use(AutologinContext);
}

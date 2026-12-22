import { create } from 'zustand';
import { GatewaySelector } from '../types/tauri';
import { favoriteKey } from '../types/favorites';

// Gateways, countries and regions the daemon must never select.
type ExcludedStore = {
  excluded: GatewaySelector[];
  hydrate: (excluded: GatewaySelector[]) => void;
  add: (selector: GatewaySelector) => void;
  remove: (selector: GatewaySelector) => void;
};

export const useExcludedStore = create<ExcludedStore>((set, get) => ({
  excluded: [],

  hydrate: (excluded) => set({ excluded }),

  add: (selector) => {
    const key = favoriteKey(selector);
    if (get().excluded.some((s) => favoriteKey(s) === key)) return;
    set((s) => ({ excluded: [...s.excluded, selector] }));
  },

  remove: (selector) => {
    const key = favoriteKey(selector);
    set((s) => ({
      excluded: s.excluded.filter((e) => favoriteKey(e) !== key),
    }));
  },
}));

export const useExcluded = () => useExcludedStore((s) => s.excluded);

import { create } from 'zustand';
import { Selector } from '../types/tauri';
import { favoriteKey } from '../types/favorites';

// Gateways, countries and regions the daemon must never select.
type ExcludedStore = {
  excluded: Selector[];
  hydrate: (excluded: Selector[]) => void;
  add: (selector: Selector) => void;
  remove: (selector: Selector) => void;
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

const NERD_QUERY = 'nerd';

/**
 * Nerd mode is a secret: its switch shows only for a search containing "nerd",
 * and stays listed once it is on, so it can be turned off. This rule, not a
 * match on the translated title, decides, so it works in every language.
 */
export function showNerdMode(nerdMode: boolean, query: string): boolean {
  return nerdMode || query.toLowerCase().includes(NERD_QUERY);
}

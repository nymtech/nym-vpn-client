// Settings search matching (#7186), kept free of React so it stays easy to test

// ignore case and accents, so "ecran" finds "Écran"
export const fold = (text: string) =>
  text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

const isWordChar = (char: string) => /[\p{L}\p{N}]/u.test(char);

// `search` must already be folded: true when it appears anywhere in `text`
export const matchesText = (text: string, search: string) =>
  fold(text).includes(search);

// `search` must already be folded: true when it starts a word in `keyword`,
// so "ssh" finds "SSH" and "port" finds "SOCKS5 port", but "ock" finds nothing
export function matchesKeyword(keyword: string, search: string) {
  if (!search) {
    return false;
  }
  const text = fold(keyword);
  let at = text.indexOf(search);
  while (at >= 0) {
    if (at === 0 || !isWordChar(text[at - 1])) {
      return true;
    }
    at = text.indexOf(search, at + 1);
  }
  return false;
}

export type SearchableRow = {
  title: string;
  desc?: unknown;
  keywords?: string[];
};

// `search` must already be folded. Returns null when the row does not match,
// `{ keyword: null }` when it matches on its own title or text description,
// and the keyword that hit when it matches through a keyword alone
export function rowMatch(
  row: SearchableRow,
  search: string,
): { keyword: string | null } | null {
  if (
    matchesText(row.title, search) ||
    (typeof row.desc === 'string' && matchesText(row.desc, search))
  ) {
    return { keyword: null };
  }
  const keyword = row.keywords?.find((k) => matchesKeyword(k, search));
  return keyword ? { keyword } : null;
}

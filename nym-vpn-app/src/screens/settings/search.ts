// Settings search matching (#7186), kept free of React so it stays easy to test

// ignore case and accents, so "ecran" finds "Écran"
export const fold = (text: string) =>
  text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

const endsInWordChar = /[\p{L}\p{N}]$/u;

// scripts written without spaces between words, so any character can start
// one. Korean (Hangul) is left out: it puts spaces between words, so it needs
// a word start like Latin
const cjk = '\\p{Script=Han}\\p{Script=Hiragana}\\p{Script=Katakana}';
const startsInCjk = new RegExp(`^[${cjk}]`, 'u');
const endsInCjk = new RegExp(`[${cjk}]$`, 'u');

// true when a match at `at` starts a word: at the start, after a non
// letter/digit, or next to a CJK character (so "主题" finds "深色主题")
function startsWord(text: string, at: number) {
  const before = text.slice(0, at);
  return (
    !endsInWordChar.test(before) ||
    endsInCjk.test(before) ||
    startsInCjk.test(text.slice(at))
  );
}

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
    if (startsWord(text, at)) {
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

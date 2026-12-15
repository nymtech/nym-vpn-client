import { expect, test } from '@playwright/test';
import {
  fold,
  matchesKeyword,
  rowMatch,
} from '../../src/screens/settings/search';

// pure functions, no page: Playwright is the only test runner in this app
test.describe('Settings search matcher', () => {
  test('matchesKeyword needs a word start', () => {
    expect(matchesKeyword('深色主题', fold('主题'))).toBe(true);
    expect(matchesKeyword('Packet mixing', fold('pack'))).toBe(true);
    expect(matchesKeyword('Packet mixing', fold('acket'))).toBe(false);
    expect(matchesKeyword('Dark theme', fold('DÁRK'))).toBe(true);
    expect(matchesKeyword('다크 테마', fold('마'))).toBe(false);
  });

  test('rowMatch reports the keyword only when it alone matched', () => {
    const row = { title: 'Display', desc: 'Display size', keywords: ['zoom'] };
    expect(rowMatch(row, fold('display'))).toEqual({ keyword: null });
    expect(rowMatch(row, fold('zoom'))).toEqual({ keyword: 'zoom' });
  });
});

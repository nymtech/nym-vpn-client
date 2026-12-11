import { expect, test } from '@playwright/test';
import { fold, matchesWordStart } from '../../src/screens/settings/search';
import { settings } from '../../src/screens/settings/settingsIndex';

// pure functions, no page: Playwright is the only test runner in this app
test.describe('Settings search matcher', () => {
  test('matchesWordStart needs a word start', () => {
    expect(matchesWordStart('深色主题', fold('主题'))).toBe(true);
    expect(matchesWordStart('Packet mixing', fold('pack'))).toBe(true);
    expect(matchesWordStart('Packet mixing', fold('acket'))).toBe(false);
    expect(matchesWordStart('Dark theme', fold('DÁRK'))).toBe(true);
    expect(matchesWordStart('다크 테마', fold('마'))).toBe(false);
  });

  test('the settings index names each setting once', () => {
    const ids = settings.map((s) => s.id);
    expect(ids).toEqual([...new Set(ids)]);
  });
});

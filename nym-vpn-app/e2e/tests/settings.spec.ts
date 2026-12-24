import { expect, test } from '@playwright/test';
import MainPage from '../pages/MainPage';
import SettingsPage from '../pages/SettingsPage';

test.describe('Settings', () => {
  let settingsPage: SettingsPage;

  test.beforeEach(async ({ page }) => {
    settingsPage = new SettingsPage(page);
    await settingsPage.goto();
  });

  test('renders settings screen correctly', async ({ page }) => {
    await expect(page.getByText('Settings', { exact: true })).toBeVisible();
  });

  test('renders all settings correctly', async () => {
    await expect(settingsPage.row('Your account')).toBeVisible();
    await expect(settingsPage.row('Support &')).toBeVisible();
    await expect(settingsPage.row('Kill switch')).toBeVisible();
    await expect(settingsPage.row('Block ads')).toBeVisible();
    await expect(settingsPage.row('Support IPv6')).toBeVisible();
    await expect(settingsPage.row('Bypass LAN')).toBeVisible();
    await expect(settingsPage.row('Customize DNS')).toBeVisible();
    await expect(settingsPage.row('Anti-censorship')).toBeVisible();
    await expect(settingsPage.row('Connection profiles')).toBeVisible();
    await expect(settingsPage.row('Mixnet tuning')).toBeVisible();
    await expect(settingsPage.row('App & wallet proxy')).toBeVisible();
    await expect(settingsPage.row('Launch at startup')).toBeVisible();
    await expect(settingsPage.row('Appearance')).toBeVisible();
    await expect(settingsPage.row('Data, privacy')).toBeVisible();
    await expect(settingsPage.row('Legal')).toBeVisible();
    await expect(settingsPage.logoutButton).toBeVisible();
    await expect(settingsPage.quitButton).toBeVisible();
    await expect(settingsPage.appVersion).toBeVisible();
    await expect(settingsPage.daemonVersion).toBeVisible();
    await expect(settingsPage.networkName).toHaveText('mainnet');
  });

  test('search keeps matches under their section with their description', async ({
    page,
  }) => {
    await settingsPage.search('dns');
    await expect(settingsPage.row('Customize DNS')).toBeVisible();
    await expect(page.getByText('Connection', { exact: true })).toBeVisible();
    await expect(settingsPage.row('Kill switch')).toBeHidden();

    await settingsPage.search('kill');
    await expect(settingsPage.row('Kill switch')).toContainText(
      'Always on to protect your data',
    );
    await expect(settingsPage.quitButton).toBeHidden();
  });

  test('search matches a row by its description', async () => {
    await settingsPage.search('local network');
    await expect(settingsPage.row('Bypass LAN')).toBeVisible();
    await expect(settingsPage.row('Kill switch')).toBeHidden();
  });

  test('search on a section heading keeps the whole section', async () => {
    await settingsPage.search('routing');
    await expect(settingsPage.row('Split tunneling')).toBeVisible();
    await expect(settingsPage.row('App & wallet proxy')).toBeVisible();
    await expect(settingsPage.row('Legal')).toBeHidden();
  });

  test('search finds Log out and Quit like any other item', async () => {
    await settingsPage.search('log out');
    await expect(settingsPage.logoutButton).toBeVisible();
    await expect(settingsPage.quitButton).toBeHidden();
    await expect(settingsPage.noResults).toBeHidden();

    await settingsPage.search('quit');
    await expect(settingsPage.quitButton).toBeVisible();
    await expect(settingsPage.logoutButton).toBeHidden();
  });

  test('search ignores accents and case in keywords', async () => {
    await settingsPage.search('DÁRK');
    await expect(settingsPage.row('Appearance')).toContainText(
      'Includes Dark theme',
    );
  });

  test('search skips settings a subpage shows only under a condition', async () => {
    await settingsPage.search('tls');
    await expect(settingsPage.row('Anti-censorship')).toBeHidden();

    await settingsPage.search('socks');
    await expect(settingsPage.row('Geo-exclusion')).toBeHidden();

    await settingsPage.search('disguise');
    await expect(settingsPage.row('Anti-censorship')).toBeHidden();
  });

  test('a keyword matches only at a word start', async () => {
    await settingsPage.search('acket');
    await expect(settingsPage.row('Mixnet tuning')).toBeHidden();

    await settingsPage.search('pack');
    await expect(settingsPage.row('Mixnet tuning')).toContainText(
      'Includes Packet mixing',
    );
  });

  // every keyword is shown on the subpage its row opens, except Dark and
  // Light theme, which sit one tap deeper under Display theme
  const keywordTargets: [keyword: string, row: string, via?: string][] = [
    ['Background cover traffic rate', 'Mixnet tuning'],
    ['Packet mixing', 'Mixnet tuning'],
    ['Display theme', 'Appearance'],
    ['Dark theme', 'Appearance', 'Display theme'],
    ['Light theme', 'Appearance', 'Display theme'],
    ['Language', 'Appearance'],
    ['Your app errors & crashes', 'Data, privacy'],
    ['Run diagnostics', 'Data, privacy'],
  ];
  for (const [keyword, row, via] of keywordTargets) {
    test(`keyword "${keyword}" leads to the page that shows it`, async ({
      page,
    }) => {
      await settingsPage.search(keyword);
      await expect(settingsPage.row(row)).toContainText(`Includes ${keyword}`);
      await settingsPage.openRow(row);
      await expect(settingsPage.searchInput).toBeHidden();
      if (via) {
        await expect(settingsPage.row(via)).toBeVisible();
        await settingsPage.openRow(via);
      }
      await expect(
        page.getByText(keyword, { exact: true }).first(),
      ).toBeVisible();
    });
  }

  test('a row that matches on its own title shows no keyword hint', async () => {
    await settingsPage.search('mix');
    const row = settingsPage.row('Mixnet tuning');
    await expect(row).toContainText('Customize traffic patterns');
    await expect(row).not.toContainText('Includes');
  });

  test('Log out asks first: Cancel keeps the account, Log out ends it', async () => {
    await settingsPage.logoutButton.click();
    await expect(settingsPage.logoutDialogTitle).toBeVisible();
    await expect(settingsPage.logoutDialog).toContainText(
      "Without your passphrase, you can't log back in.",
    );

    await settingsPage.logoutDialog
      .getByRole('button', { name: 'Cancel' })
      .click();
    await expect(settingsPage.logoutDialogTitle).toBeHidden();
    await expect(settingsPage.row('Your account')).toBeVisible();

    await settingsPage.logout();
    await expect(settingsPage.getStartedButton).toBeVisible();
    await expect(settingsPage.logoutButton).toBeHidden();
  });

  test('search finds the account row by its own title', async () => {
    await settingsPage.search('your account');
    await expect(settingsPage.row('Your account')).toBeVisible();
    await expect(settingsPage.noResults).toBeHidden();
  });

  test('search with no match shows no results and clearing restores the list', async () => {
    await settingsPage.search('zzz');
    await expect(settingsPage.noResults).toBeVisible();
    await expect(settingsPage.quitButton).toBeHidden();

    await settingsPage.search('');
    await expect(settingsPage.noResults).toBeHidden();
    await expect(settingsPage.row('Your account')).toBeVisible();
    await expect(settingsPage.row('Legal')).toBeVisible();
    await expect(settingsPage.quitButton).toBeVisible();
  });

  test('closes settings screen correctly', async ({ page }) => {
    const mainPage = new MainPage(page);
    await mainPage.goto();
    await mainPage.settingsButton.click();
    await expect(page).toHaveURL(/\/settings$/);

    await settingsPage.backButton.click();

    await expect(page).toHaveURL(/\/home/);
    await expect(mainPage.statusText).toBeVisible();
  });

  test('navigates to DNS customization', async ({ page }) => {
    await settingsPage.openRow('Customize DNS');

    await expect(page).toHaveURL(/\/settings\/dns/);
    await expect(settingsPage.dnsAddressInput).toBeVisible();
  });

  test('navigates to anti-censorship', async ({ page }) => {
    await settingsPage.openRow('Anti-censorship');

    await expect(page).toHaveURL(/\/settings\/anti-censorship/);
    await expect(settingsPage.bridgeModeGroup).toBeVisible();
  });

  test('navigates to appearance', async ({ page }) => {
    await settingsPage.openRow('Appearance');

    await expect(page).toHaveURL(/\/settings\/appearance/);
    await expect(settingsPage.displayModeRow).toBeVisible();
  });

  test('navigates to notifications', async ({ page }) => {
    await settingsPage.openRow('Notifications');

    await expect(page).toHaveURL(/\/settings\/notifications/);
  });
});

test.describe('Settings - anti censorship', () => {
  let settingsPage: SettingsPage;

  test.beforeEach(async ({ page }) => {
    settingsPage = new SettingsPage(page);
    await settingsPage.goto('/settings/anti-censorship');
  });

  test('renders anti censorship settings correctly', async () => {
    await expect(settingsPage.bridgeModeGroup).toBeVisible();
    await expect(settingsPage.stealthApiToggle).toBeVisible();
  });

  test('selects the bridge mode', async () => {
    const off = settingsPage.bridgeModeOption('off');
    const auto = settingsPage.bridgeModeOption('auto');
    await expect(off).toHaveAttribute('aria-checked', 'true');
    await expect(auto).toHaveAttribute('aria-checked', 'false');

    await auto.click();

    await expect(auto).toHaveAttribute('aria-checked', 'true');
    await expect(off).toHaveAttribute('aria-checked', 'false');
  });

  test('shows the transport picker only while bridges are always on', async () => {
    await expect(settingsPage.transportGroup).toBeHidden();

    await settingsPage.bridgeModeOption('on').click();
    await expect(settingsPage.transportGroup).toBeVisible();

    await settingsPage.bridgeModeOption('auto').click();
    await expect(settingsPage.transportGroup).toBeHidden();
  });

  test('keeps a pinned transport visible on Auto until it is cleared', async ({
    page,
  }) => {
    const disclaimer = page.getByText(/your pin has no effect/);
    await settingsPage.bridgeModeOption('on').click();
    await settingsPage.transportOption('tls').click();
    await expect(settingsPage.transportOption('tls')).toHaveAttribute(
      'aria-checked',
      'true',
    );

    await settingsPage.bridgeModeOption('auto').click();
    await expect(settingsPage.transportOption('tls')).toHaveAttribute(
      'aria-checked',
      'true',
    );
    await expect(disclaimer).toBeVisible();

    await settingsPage.transportOption('auto').click();
    await expect(settingsPage.transportGroup).toBeHidden();
  });
});

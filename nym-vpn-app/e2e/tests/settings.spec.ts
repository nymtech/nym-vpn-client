import { readFileSync } from 'fs';
import { Page, expect, test } from '@playwright/test';
import {
  settings,
  settingsRoute,
} from '../../src/screens/settings/settingsIndex';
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

  test('search on a section heading keeps the rows of that section', async () => {
    await settingsPage.search('routing');
    await expect(settingsPage.row('Split tunneling')).toBeVisible();
    await expect(settingsPage.row('App & wallet proxy')).toBeVisible();
    await expect(settingsPage.row('Legal')).toBeHidden();
    await expect(settingsPage.setting('geo-exclusion.enable')).toBeHidden();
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

  test('search finds a subpage setting and shows where it is', async () => {
    await settingsPage.search('DÁRK');
    const result = settingsPage.setting('appearance.theme.dark');
    await expect(result).toContainText('Dark theme');
    await expect(result).toContainText('Appearance › Display theme');
    await expect(settingsPage.row('Kill switch')).toBeHidden();
  });

  test('a subpage setting matches only where a word starts', async () => {
    await settingsPage.search('acket');
    await expect(settingsPage.noResults).toBeVisible();

    await settingsPage.search('pack');
    await expect(
      settingsPage.setting('mixnet-tuning.mixing-delay'),
    ).toContainText('Packet mixing');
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

    await settingsPage.search('log out');
    await expect(settingsPage.noResults).toBeVisible();
    await settingsPage.search('get started');
    await expect(settingsPage.getStartedButton).toBeVisible();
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

type Reveal = (settingsPage: SettingsPage, page: Page) => Promise<void>;

const loggedOut: Reveal = (settingsPage) => settingsPage.logout();
const bridgesOn: Reveal = async (settingsPage) => {
  await settingsPage.openRow('Anti-censorship');
  await settingsPage.bridgeModeOption('auto').click();
  await settingsPage.backButton.click();
};
const geoExclusionOn: Reveal = async (settingsPage, page) => {
  await settingsPage.openRow('Geo-exclusion');
  await page.getByRole('button', { name: 'Enable geo-exclusion' }).click();
  await settingsPage.backButton.click();
};
const proxyOn: Reveal = async (settingsPage, page) => {
  await settingsPage.openRow('App & wallet proxy');
  await page.getByRole('button', { name: 'Enable proxy' }).click();
  await expect(page.getByText('SOCKS5 URL')).toBeVisible();
  await settingsPage.backButton.click();
};

// conditional entries the dev-browser mocks hide, and the steps that show them
const hiddenInMocks: Record<string, Reveal | undefined> = {
  'account.get-started': loggedOut,
  // the mocked account always has a plan
  'account.choose-plan': undefined,
  'anti-censorship.transport': bridgesOn,
  'anti-censorship.transport.quic': bridgesOn,
  'anti-censorship.transport.tls': bridgesOn,
  'anti-censorship.transport.ssh': bridgesOn,
  'geo-exclusion.port': geoExclusionOn,
  'geo-exclusion.excluded-regions': geoExclusionOn,
  'geo-exclusion.setup-instructions': geoExclusionOn,
  'app-proxy.socks5-url': proxyOn,
  'app-proxy.http-rpc-url': proxyOn,
};

const english = (label: string) => {
  const [namespace, key] = label.split(':');
  const file = new URL(`../../src/i18n/en/${namespace}.json`, import.meta.url);
  return key
    .split('.')
    .reduce<unknown>(
      (node, part) => (node as Record<string, unknown>)[part],
      JSON.parse(readFileSync(file, 'utf8')),
    ) as string;
};

// drift guard: each index entry is searched by its label, opened and found
test.describe('Settings search index', () => {
  let settingsPage: SettingsPage;

  // the size of the app window, so a control down a page needs the scroll
  test.use({ viewport: { width: 328, height: 710 } });

  test.beforeEach(async ({ page }) => {
    // the license lists are generated at build time, so serve one of each
    await page.route('**/licenses-rust.json', (route) =>
      route.fulfill({
        json: [{ name: 'a', version: '1.0.0', license: 'MIT' }],
      }),
    );
    await page.route('**/licenses-js.json', (route) =>
      route.fulfill({ json: { 'a@1.0.0': { licenses: 'MIT' } } }),
    );
    settingsPage = new SettingsPage(page);
    await settingsPage.goto();
  });

  for (const entry of settings) {
    const label = english(entry.label);

    test(`"${label}" (${entry.id})`, async ({ page }) => {
      const result = settingsPage.setting(entry.id);

      if (entry.id in hiddenInMocks) {
        await settingsPage.search(label);
        await expect(settingsPage.searchInput).toHaveValue(label);
        await expect(result).toBeHidden();
        const reveal = hiddenInMocks[entry.id];
        if (!reveal) {
          return;
        }
        await settingsPage.search('');
        await reveal(settingsPage, page);
      }

      await settingsPage.search(label);
      await expect(result).toContainText(label);
      if (entry.route === settingsRoute) {
        return;
      }
      await expect(result).toContainText(entry.path.map(english).join(' › '));
      await result.click();

      await expect(page).toHaveURL(new RegExp(`${entry.route}$`));
      const control = settingsPage.searchTarget(entry.id);
      await expect(control).toContainText(label);
      await expect(control).toBeInViewport({ ratio: 1 });
    });
  }

  test('Back from a result shows Settings from the top, and marks nothing', async () => {
    await settingsPage.search('logs');
    await settingsPage.setting('privacy.logs').click();
    await settingsPage.searchTarget('privacy.logs').click();
    await settingsPage.backButton.click();
    await expect(settingsPage.setting('privacy.logs')).toBeVisible();
    await expect(settingsPage.searchTarget('privacy.logs')).toHaveCount(0);

    await settingsPage.backButton.click();
    await expect(settingsPage.searchInput).toBeInViewport({ ratio: 1 });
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
});

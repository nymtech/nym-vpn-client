import { Locator, Page, expect, test } from '@playwright/test';
import MainPage from '../pages/MainPage';
import SettingsPage from '../pages/SettingsPage';

/** Codes with a special meaning are listed in the `redeem_code` mock. */
test.describe('Redeem a code', () => {
  let mainPage: MainPage;
  let settingsPage: SettingsPage;
  let title: Locator;
  let codeInput: Locator;
  let connectAfter: Locator;
  let redeemButton: Locator;
  let cancelButton: Locator;

  const emitAccountState = (page: Page, payload: string) =>
    page.evaluate(
      (state) =>
        (
          window as unknown as {
            __TAURI_INTERNALS__: {
              invoke: (cmd: string, args: unknown) => Promise<unknown>;
            };
          }
        ).__TAURI_INTERNALS__.invoke('plugin:event|emit', {
          event: 'account-state',
          payload: state,
        }),
      payload,
    );

  const redeem = async (code: string) => {
    await codeInput.fill(code);
    await redeemButton.click();
  };

  test.beforeEach(async ({ page }) => {
    mainPage = new MainPage(page);
    settingsPage = new SettingsPage(page);
    title = page.getByRole('heading', { name: 'Redeem a code' });
    codeInput = page.getByPlaceholder('Code or link');
    connectAfter = page.getByRole('switch', {
      name: 'Connect after redeeming',
    });
    redeemButton = page.getByRole('button', { name: 'Redeem', exact: true });
    cancelButton = page.getByRole('button', { name: 'Cancel' });
  });

  test.describe('from Settings', () => {
    test.beforeEach(async ({ page }) => {
      await page.goto('/technical-optin');
      await page.getByRole('button', { name: 'Continue' }).click();
      await mainPage.settingsButton.click();
      await settingsPage.openRow('Redeem a code');
      await expect(title).toBeVisible();
    });

    test('redeems and connects', async ({ page }) => {
      await expect(redeemButton).toBeDisabled();
      await expect(connectAfter).toBeChecked();

      await codeInput.fill('TESTCODE01');
      await codeInput.press('Enter');

      await expect(page).toHaveURL(/\/home/);
      await expect(page.getByText('Free pass activated')).toBeVisible();
      await expect(mainPage.disconnectButton).toBeVisible({ timeout: 15_000 });
    });

    test('does not connect when the switch is off', async ({ page }) => {
      await page.getByText('Connect after redeeming').click();
      await expect(connectAfter).not.toBeChecked();
      await redeem('TESTCODE01');

      await expect(page).toHaveURL(/\/home/);
      await page.waitForTimeout(1500);
      await expect(mainPage.connectButton).toBeVisible();
    });

    test('connects an account that had no plan, skipping the plan picker', async ({
      page,
    }) => {
      await emitAccountState(page, 'no-subscription');
      await redeem('TESTCODE01');

      await expect(mainPage.disconnectButton).toBeVisible({ timeout: 15_000 });
      await expect(page).toHaveURL(/\/home/);
    });

    test('drops the connect request when the account cannot connect', async ({
      page,
    }) => {
      await redeem('MAXDEVICE');
      await expect(page).toHaveURL(/\/home/);
      await page.waitForTimeout(1000);

      await emitAccountState(page, 'ready');
      await page.waitForTimeout(500);
      await expect(mainPage.connectButton).toBeVisible();
    });

    test('shows why a code was refused and lets the user retry', async ({
      page,
    }) => {
      await redeem('USED0000');
      const error = page.getByRole('alert');
      await expect(error).toHaveText('This code has already been used.');
      await expect(title).toBeVisible();

      await codeInput.fill('TESTCODE01');
      await expect(error).toBeHidden();
      await expect(redeemButton).toBeEnabled();
    });

    test('stays open while redeeming, and clears the code once closed', async ({
      page,
    }) => {
      await redeem('USED0000');
      await expect(cancelButton).toBeDisabled();
      await page.keyboard.press('Escape');
      await expect(page.getByRole('alert')).toBeVisible();

      await cancelButton.click();
      await expect(title).toBeHidden();
      await settingsPage.openRow('Redeem a code');
      await expect(codeInput).toHaveValue('');
      await expect(page.getByRole('alert')).toBeHidden();
    });
  });

  test('settings search finds it', async ({ page }) => {
    await page.goto('/settings');
    await settingsPage.search('redeem');
    await expect(settingsPage.row('Redeem a code')).toBeVisible();
    await expect(settingsPage.row('Kill switch')).toBeHidden();
  });

  test('logged out, redeems from Welcome and connects after the opt-in', async ({
    page,
  }) => {
    await settingsPage.goto();
    await settingsPage.logout();
    await expect(settingsPage.row('Redeem a code')).toBeVisible();
    await settingsPage.getStartedButton.click();
    await page.getByRole('button', { name: 'Get Started' }).click();
    await page.getByRole('button', { name: 'Redeem a code' }).click();
    await redeem('TESTCODE01');

    await expect(page).toHaveURL(/\/technical-optin/);
    await page.waitForTimeout(1000);
    await page.getByRole('button', { name: 'Continue' }).click();
    await expect(mainPage.disconnectButton).toBeVisible({ timeout: 15_000 });
  });
});

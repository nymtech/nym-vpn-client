import { expect, test } from '@playwright/test';
import MainPage from '../pages/MainPage';

test.describe('Connection', () => {
  let mainPage: MainPage;

  test.beforeEach(async ({ page }) => {
    mainPage = new MainPage(page);
    await mainPage.goto();
  });

  test('shows the connecting state after tapping connect', async () => {
    await mainPage.connectButton.click();
    await expect(mainPage.cancelButton).toBeVisible();
    await expect(mainPage.statusText).toBeVisible();
  });

  test('blocked offers to disconnect, not to cancel', async ({ page }) => {
    await mainPage.connectButton.click();
    await expect(mainPage.disconnectButton).toBeVisible({ timeout: 15_000 });

    // offline mid-session: the kill switch holds traffic until reconnect
    await page.evaluate(() =>
      (
        window as unknown as {
          __TAURI_INTERNALS__: {
            invoke: (cmd: string, args: unknown) => Promise<unknown>;
          };
        }
      ).__TAURI_INTERNALS__.invoke('plugin:event|emit', {
        event: 'tunnel-state',
        payload: { state: { offline: { reconnect: true } }, error: null },
      }),
    );

    await expect(mainPage.statusText).toHaveText(
      'Kill switch is blocking traffic',
    );
    await expect(mainPage.disconnectButton).toBeVisible();
    await expect(mainPage.cancelButton).toHaveCount(0);
  });

  test('rings stay faded once disconnected', async ({ page }) => {
    const fills = page
      .getByTestId('connection-rings')
      .locator('circle[stroke-opacity]');
    await expect(fills).toHaveCount(3);

    await mainPage.connectButton.click();
    await expect(mainPage.disconnectButton).toBeVisible({ timeout: 15_000 });
    for (const ring of await fills.all()) {
      await expect(ring).toHaveAttribute('stroke-opacity', '1');
    }

    await mainPage.disconnectButton.click();
    await expect(mainPage.connectButton).toBeVisible({ timeout: 15_000 });
    for (const ring of await fills.all()) {
      await expect(ring).toHaveAttribute('stroke-opacity', '0.15');
    }
  });

  test('connects to VPN correctly', async () => {
    await expect(mainPage.statusText).toHaveText('Not protected');

    await mainPage.connectButton.click();

    await expect(mainPage.disconnectButton).toBeVisible({ timeout: 15_000 });
    await expect(mainPage.connectionTimer).toBeVisible();
    await expect(mainPage.statusText).toHaveCount(0);
  });

  test('resolves entry and exit servers once connected', async () => {
    await mainPage.connectButton.click();
    await expect(mainPage.disconnectButton).toBeVisible({ timeout: 15_000 });
    await expect(mainPage.serverRow('Entry')).not.toContainText('Random');
    await expect(mainPage.serverRow('Exit')).not.toContainText('Random');
  });

  test('shows the exit address and plays the route only while connected', async ({
    page,
  }) => {
    const exitAddress = page.getByTestId('exit-address');
    const face = page.locator('[data-testid^="marker-face-"]');
    await expect(exitAddress).toHaveCount(0);
    await expect(face).toHaveAttribute('data-lit', 'false');

    await mainPage.connectButton.click();
    // while connecting (Cancel showing) the pill stays hidden
    await expect(mainPage.cancelButton).toBeVisible();
    await expect(exitAddress).toHaveCount(0);
    await expect(mainPage.disconnectButton).toBeVisible({ timeout: 15_000 });
    await expect(exitAddress).toBeVisible();
    await expect(face).toHaveAttribute('data-playing', 'true');

    await mainPage.disconnectButton.click();
    await expect(mainPage.connectButton).toBeVisible({ timeout: 15_000 });
    await expect(exitAddress).toHaveCount(0);
    await expect(face).toHaveAttribute('data-lit', 'false');
  });

  test('disconnects from VPN correctly', async () => {
    await mainPage.connectButton.click();
    await expect(mainPage.disconnectButton).toBeVisible({ timeout: 15_000 });

    await mainPage.disconnectButton.click();

    await expect(mainPage.connectButton).toBeVisible({ timeout: 15_000 });
    await expect(mainPage.statusText).toHaveText('Not protected');
    await expect(mainPage.connectionTimer).toHaveCount(0);
  });

  test('connects from different modes correctly', async () => {
    await mainPage.fastMode.click();
    await expect(mainPage.fastMode).toHaveAttribute('aria-pressed', 'true');
    await mainPage.connectButton.click();
    await expect(mainPage.disconnectButton).toBeVisible({ timeout: 15_000 });
    await mainPage.disconnectButton.click();
    await expect(mainPage.statusText).toHaveText('Not protected', {
      timeout: 15_000,
    });

    await mainPage.mixnetMode.click();
    await expect(mainPage.mixnetMode).toHaveAttribute('aria-pressed', 'true');
    await mainPage.connectButton.click();
    await expect(mainPage.disconnectButton).toBeVisible({ timeout: 15_000 });
    await mainPage.disconnectButton.click();
    await expect(mainPage.statusText).toHaveText('Not protected', {
      timeout: 15_000,
    });
  });

  test('keeps the mode toggle available while connected', async () => {
    await mainPage.connectButton.click();
    await expect(mainPage.disconnectButton).toBeVisible({ timeout: 15_000 });

    await expect(mainPage.fastMode).toBeVisible();
    await expect(mainPage.mixnetMode).toBeVisible();
  });
});

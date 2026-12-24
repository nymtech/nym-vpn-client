import { Page, expect, test } from '@playwright/test';
import SettingsPage from '../pages/SettingsPage';

/** Sends a daemon event to the app; the mocked session ids start at 1. */
async function emitPairingResult(
  page: Page,
  sessionId: number,
  result: string,
) {
  await page.evaluate(
    (payload) =>
      (
        window as unknown as {
          __TAURI_INTERNALS__: {
            invoke: (cmd: string, args: unknown) => Promise<void>;
          };
        }
      ).__TAURI_INTERNALS__.invoke('plugin:event|emit', {
        event: 'device-pairing',
        payload,
      }),
    { sessionId, result },
  );
}

test.describe('Pair a device', () => {
  let settingsPage: SettingsPage;

  test.beforeEach(async ({ page }) => {
    settingsPage = new SettingsPage(page);
    await settingsPage.goto();
    await settingsPage.accountRow.click();
    await settingsPage.pairDeviceButton.click();
    await expect(settingsPage.pairingQrCode).toBeVisible();
  });

  test('shares the account once the user confirms the codes match', async ({
    page,
  }) => {
    await expect(page.getByText(/Code expires in 2:5\d/)).toBeVisible();

    await expect(page.getByText('Do the codes match?')).toBeVisible();
    await expect(
      page.getByRole('img', { name: 'Pairing code 0 4 2 9 1 7' }),
    ).toBeVisible();
    await expect(settingsPage.pairingQrCode).toBeHidden();

    await page.getByRole('button', { name: 'Codes match' }).click();
    await expect(page.getByText('Device paired')).toBeVisible();

    await page.getByRole('button', { name: 'Done' }).click();
    await expect(page.getByText('Device paired')).toBeHidden();
  });

  test('stays open on Escape while the other device can still join', async ({
    page,
  }) => {
    await page.keyboard.press('Escape');
    await expect(settingsPage.pairingQrCode).toBeVisible();
    await expect(page.getByText('Do the codes match?')).toBeVisible();
  });

  test('a cancelled pairing does not end the next one', async ({ page }) => {
    await page.getByRole('button', { name: 'Cancel' }).click();
    await expect(settingsPage.pairingQrCode).toBeHidden();

    await settingsPage.pairDeviceButton.click();
    await expect(settingsPage.pairingQrCode).toBeVisible();
    await emitPairingResult(page, 1, 'cancelled');
    await expect(page.getByText('Pairing was cancelled.')).toBeHidden();
    await expect(page.getByText('Do the codes match?')).toBeVisible();
  });

  test('an expired code can be replaced', async ({ page }) => {
    await emitPairingResult(page, 1, 'timed-out');
    await expect(
      page.getByText('The code expired before pairing finished.'),
    ).toBeVisible();

    await page.getByRole('button', { name: 'Get a new code' }).click();
    await expect(settingsPage.pairingQrCode).toBeVisible();
  });

  test('a failed pairing can be retried', async ({ page }) => {
    await emitPairingResult(page, 1, 'error');
    await expect(
      page.getByText('Pairing failed. Please try again.'),
    ).toBeVisible();

    await page.getByRole('button', { name: 'Try again' }).click();
    await expect(settingsPage.pairingQrCode).toBeVisible();
  });
});

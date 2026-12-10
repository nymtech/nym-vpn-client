import { expect, test } from '@playwright/test';
import MainPage from '../pages/MainPage';
import SettingsPage from '../pages/SettingsPage';

test.describe('Home setting pills', () => {
  test('custom DNS shows a pill that opens the DNS settings', async ({
    page,
  }) => {
    const mainPage = new MainPage(page);
    const settingsPage = new SettingsPage(page);
    const dnsPill = page.getByTestId('setting-pill-dns');

    await mainPage.goto();
    await expect(dnsPill).toHaveCount(0);

    await mainPage.settingsButton.click();
    await page.getByText('Customize DNS').click();
    await settingsPage.dnsAddressInput.fill('192.168.1.1');
    await settingsPage.addDnsButton.click();
    await settingsPage.saveChangesButton.click();
    await settingsPage.customDnsToggle.getByRole('switch').click();
    await settingsPage.backButton.click();
    await settingsPage.backButton.click();

    await expect(page).toHaveURL(/\/home$/);
    await expect(dnsPill).toHaveText(/DNS\s*Custom/);

    await dnsPill.click();
    await expect(page).toHaveURL(/\/settings\/dns$/);
  });
});

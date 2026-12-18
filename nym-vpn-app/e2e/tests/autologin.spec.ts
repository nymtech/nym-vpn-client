import { expect, Page, test } from '@playwright/test';
import MainPage from '../pages/MainPage';
import SettingsPage from '../pages/SettingsPage';

type Invoke = (
  cmd: string,
  args?: Record<string, unknown>,
  options?: unknown,
) => Promise<unknown>;
type IpcWindow = Window & {
  __TAURI_INTERNALS__: { invoke: Invoke };
  ipcLog: { cmd: string; event: unknown }[];
};

const DeepLinkEvent = 'deep-link://new-url';

/**
 * Logs every IPC call from now on. With `failAutologin`,
 * `get_autologin_deeplink` rejects, as it does when the daemon can't reach the
 * account API.
 */
async function spyIpc(page: Page, { failAutologin = false } = {}) {
  await page.evaluate((fail) => {
    const w = window as unknown as IpcWindow;
    const invoke = w.__TAURI_INTERNALS__.invoke;
    w.ipcLog = [];
    w.__TAURI_INTERNALS__.invoke = (cmd, args, options) => {
      w.ipcLog.push({ cmd, event: args?.event });
      if (fail && cmd === 'get_autologin_deeplink') {
        return Promise.reject(new Error('account API unreachable'));
      }
      return invoke(cmd, args, options);
    };
  }, failAutologin);
}

function ipcCount(page: Page, cmd: string, event?: string) {
  return page.evaluate(
    ([cmd, event]) =>
      (window as unknown as IpcWindow).ipcLog.filter(
        (c) => c.cmd === cmd && (event === undefined || c.event === event),
      ).length,
    [cmd, event] as const,
  );
}

/** Deep-link listeners registered and not yet removed. */
async function deepLinkListeners(page: Page) {
  return (
    (await ipcCount(page, 'plugin:event|listen', DeepLinkEvent)) -
    (await ipcCount(page, 'plugin:event|unlisten', DeepLinkEvent))
  );
}

function emit(page: Page, event: string, payload: unknown) {
  return page.evaluate(
    ([event, payload]) =>
      (window as unknown as IpcWindow).__TAURI_INTERNALS__.invoke(
        'plugin:event|emit',
        { event, payload },
      ),
    [event, payload] as const,
  );
}

test.describe('Autologin', () => {
  let mainPage: MainPage;
  let settingsPage: SettingsPage;

  const toast = (page: Page, title: string) =>
    page.getByRole('dialog', { name: title });
  const spinner = (page: Page) => page.getByTestId('button-spinner');
  const pinDialog = (page: Page) =>
    page.getByRole('heading', { name: 'Pin code' });

  test.beforeEach(async ({ page }) => {
    mainPage = new MainPage(page);
    settingsPage = new SettingsPage(page);
    // the deep-link wait is 10 minutes, so tests fast-forward the clock
    await page.clock.install();
    await mainPage.goto();
  });

  test.describe('Select plan', () => {
    const choosePlan = (page: Page) =>
      page.getByRole('button', { name: /Choose plan/ });

    // reached from Home, so the back button stays inside the app
    async function openSelectPlan(page: Page) {
      await emit(page, 'account-state', 'no-subscription');
      await choosePlan(page).click();
      await expect(page).toHaveURL(/\/account\/select-a-plan/);
    }

    test('a failed autologin clears the spinner and can be retried', async ({
      page,
    }) => {
      await spyIpc(page, { failAutologin: true });
      await openSelectPlan(page);

      await choosePlan(page).click();
      await expect(toast(page, 'Autologin initialization error')).toBeVisible();
      await expect(spinner(page)).toHaveCount(0);
      expect(await deepLinkListeners(page)).toBe(0);

      await choosePlan(page).click();
      await expect.poll(() => ipcCount(page, 'get_autologin_deeplink')).toBe(2);
    });

    test('leaving the page stops the deep-link timer', async ({ page }) => {
      await spyIpc(page);
      await openSelectPlan(page);

      await choosePlan(page).click();
      await expect(pinDialog(page)).toBeVisible();
      await expect.poll(() => deepLinkListeners(page)).toBe(1);
      await page.getByRole('button', { name: 'close' }).click();
      await settingsPage.backButton.click();
      await expect(page).toHaveURL(/\/home/);
      await expect.poll(() => deepLinkListeners(page)).toBe(0);

      await page.clock.fastForward('10:00');
      // a stray toast shows at once and closes itself after 5 s, so a
      // retrying toHaveCount(0) would wait it out: check once instead
      await page.waitForTimeout(1000);
      expect(await toast(page, 'Autologin timeout').count()).toBe(0);
    });

    test('leaving while autologin is loading starts no deep-link wait', async ({
      page,
    }) => {
      await page.evaluate(() => {
        const internals = (window as unknown as IpcWindow).__TAURI_INTERNALS__;
        const invoke = internals.invoke;
        internals.invoke = async (cmd, args, options) => {
          // slow, like the real call, so the page is left before it answers
          if (cmd === 'get_autologin_deeplink') {
            await new Promise((resolve) => setTimeout(resolve, 1000));
          }
          return invoke(cmd, args, options);
        };
      });
      await spyIpc(page);
      await openSelectPlan(page);

      await choosePlan(page).click();
      await settingsPage.backButton.click();
      await expect(page).toHaveURL(/\/home/);
      // the dialog is app-wide, so it still opens once the call answers
      await expect(pinDialog(page)).toBeVisible();
      await page.getByRole('button', { name: 'close' }).click();

      await page.clock.fastForward('10:00');
      await page.waitForTimeout(1000);
      expect(await toast(page, 'Autologin timeout').count()).toBe(0);
      expect(await ipcCount(page, 'plugin:event|listen', DeepLinkEvent)).toBe(
        0,
      );
    });

    test('times out after 10 minutes while the page stays open', async ({
      page,
    }) => {
      await spyIpc(page);
      await openSelectPlan(page);

      await choosePlan(page).click();
      await expect(pinDialog(page)).toBeVisible();
      await page.getByRole('button', { name: 'close' }).click();

      await page.clock.fastForward('10:00');
      await expect(toast(page, 'Autologin timeout')).toBeVisible();
      await expect(spinner(page)).toHaveCount(0);
      await expect.poll(() => deepLinkListeners(page)).toBe(0);
    });
  });

  test.describe('Your account', () => {
    const manage = (page: Page) =>
      page.getByRole('button', { name: /Manage your subscription/ });

    test.beforeEach(async () => {
      await mainPage.settingsButton.click();
      await settingsPage.accountRow.click();
    });

    test('manage subscription: a failed autologin registers no deep-link listener', async ({
      page,
    }) => {
      await spyIpc(page, { failAutologin: true });

      await manage(page).click();
      await expect(toast(page, 'Autologin initialization error')).toBeVisible();
      await expect(spinner(page)).toHaveCount(0);
      expect(await ipcCount(page, 'plugin:event|listen', DeepLinkEvent)).toBe(
        0,
      );
    });

    test('manage subscription: timing out logs no unhandled rejection', async ({
      page,
    }) => {
      const errors: string[] = [];
      page.on('console', (msg) => {
        if (msg.type() === 'error') errors.push(msg.text());
      });
      await spyIpc(page);

      await manage(page).click();
      await expect(pinDialog(page)).toBeVisible();
      await page.getByRole('button', { name: 'close' }).click();
      await page.clock.fastForward('10:00');

      // the timeout is logged either way; the prefix tells if it was handled
      await expect
        .poll(() =>
          errors.find((e) =>
            /^(Manage subscription|unhandled rejection)/.test(e),
          ),
        )
        .toMatch(/^Manage subscription error/);
    });

    test('double-clicking Renew asks for one deep link', async ({ page }) => {
      await page.evaluate(() => {
        const internals = (window as unknown as IpcWindow).__TAURI_INTERNALS__;
        const invoke = internals.invoke;
        internals.invoke = async (cmd, args, options) => {
          // a one-month plan a day from expiry shows the Renew button
          if (cmd === 'get_account_summary') {
            return {
              isSubscriptionActive: true,
              isSubscriptionStacked: false,
              isLinked: true,
              trafficResetTime: null,
              subscription: {
                subscription: {
                  kind: 'one-month',
                  isRecurring: false,
                  validUntilUtc: Math.floor(Date.now() / 1000) + 86400,
                },
              },
            };
          }
          // slow, like the real call, so both clicks land before the dialog
          if (cmd === 'get_autologin_deeplink') {
            await new Promise((resolve) => setTimeout(resolve, 500));
          }
          return invoke(cmd, args, options);
        };
      });
      await spyIpc(page);
      // the app fetches the account summary again on a state change
      await emit(page, 'account-state', 'syncing');
      await emit(page, 'account-state', 'ready');

      await page.getByRole('button', { name: /Renew now/ }).dblclick();
      expect(await ipcCount(page, 'get_autologin_deeplink')).toBe(1);
      await expect(pinDialog(page)).toBeVisible();
      await expect
        .poll(() => ipcCount(page, 'plugin:event|listen', DeepLinkEvent))
        .toBe(1);
    });
  });
});

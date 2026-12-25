// First-run wizard steps. Each step is one line of story: the
// choreography lives in the OnboardingWizard page object.

import { createBdd } from 'playwright-bdd';
import { expect } from '@playwright/test';
import { alias } from './state';
import { api, armNoReloadGuard, expectNoReload, url } from '../helpers';
import { test, type World } from './state';
import { OnboardingWizard } from '../pages/onboarding-wizard';

const { Given, Then, When } = createBdd(test);

const wizardOf = (page: World['page']) => new OnboardingWizard(page);

Given('the setup wizard has not been dismissed', async ({ request }: World) => {
  // The wizard shows once per database; arm it again after any
  // earlier scenario dismissed it.
  await api(request, 'PUT', 'api/settings', { onboarding_dismissed: false });
});

When('the grower skips through every step of the wizard', async ({ page }: World) => {
  const wizard = wizardOf(page);
  await wizard.open();
  await wizard.skipSensorBinding();
  await wizard.dismissOnPlants();
});

When('the grower binds the temperature sensor in the wizard', async ({ page }: World) => {
  const wizard = wizardOf(page);
  await wizard.open();
  await wizard.bindTemperature();
});

When(
  'starting a grow with two plants and a strain label from the wizard',
  async ({ page, state }: World) => {
    state.names.wizardGrow = alias(state, 'wizardGrow');
    const wizard = wizardOf(page);

    // Feature strip, final shape: the bind step and the plants step
    // are the whole wizard; no space or strain catalogue form anywhere.
    await wizard.expectNoSpaceOrStrainForms();

    await wizard.startGrow({
      name: state.names.wizardGrow,
      strainLabel: 'Northern Lights #5',
      plants: 2,
      namePrefix: 'Wiz',
    });
    await armNoReloadGuard(page);
    await wizard.submit();

    // Finishing navigates to the new grow's dashboard.
    await wizard.expectGrowDashboard(state.names.wizardGrow, ['Wiz 1', 'Wiz 2']);
    await expectNoReload(page);
    state.lastGrowId = new URL(page.url()).pathname.split('/').pop()!;
  },
);

Then('the temperature binding stuck', async ({ request, state }: World) => {
  const bindings = await api<{ bindings: Record<string, string> }>(
    request,
    'GET',
    `api/grows/${state.lastGrowId}/bindings`,
  );
  expect(bindings!.bindings.temperature).toBe('sensor.grow_temperature');
});

Then('the strain label shows on the dashboard', async ({ page }: World) => {
  await expect(page.getByText('Northern Lights #5')).toBeVisible();
});

Then('everything survives a reload', async ({ page, state }: World) => {
  await page.reload();
  await expect(page.getByRole('heading', { name: state.names.wizardGrow, exact: true })).toBeVisible();
  await expect(page.getByRole('link', { name: 'Wiz 1', exact: true })).toBeVisible();
});

Then('the wizard is gone for good', async ({ page }: World) => {
  await wizardOf(page).expectGoneAtRoot();
});

// Local runs reuse a long-lived stack whose database already holds
// grows, unlike the fresh one CI (and the original spec) assumed —
// so the scenario clears them itself instead of relying on order.
Given('a fresh install with nothing set up', async ({ request }: World) => {
  const grows = await api<Array<{ id: string }>>(request, 'GET', 'api/grows');
  for (const grow of grows) {
    await api(request, 'DELETE', `api/grows/${grow.id}`);
  }
  await api(request, 'PUT', 'api/settings', { onboarding_dismissed: false });
});

Then('no grow exists yet', async ({ request }: World) => {
  const grows = await api<Array<{ id: string }>>(request, 'GET', 'api/grows');
  expect(grows).toHaveLength(0);
});

Then('the wizard leaves nothing behind but its dismissal', async ({ request }: World) => {
  const status = await api<{ dismissed: boolean; has_grows: boolean }>(
    request,
    'GET',
    'api/onboarding',
  );
  expect(status.dismissed).toBe(true);
  expect(status.has_grows).toBe(false);
});

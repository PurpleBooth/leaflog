// Navigation steps: how the grower reaches the app's places. The
// routes stay here — features speak of pages, not paths.

import { createBdd } from 'playwright-bdd';
import { test, seedGrow, type World } from './state';
import { AppShell } from '../pages/app-shell';

const { Given, When } = createBdd(test);

When('the grower opens the app', async ({ page }: World) => {
  await new AppShell(page).openApp();
});

Given('a grow', async ({ request, state }: World) => {
  await seedGrow(request, state, 'grow');
});

Given('a grow page', async ({ page, request, state }: World) => {
  const id = await seedGrow(request, state, 'grow');
  await new AppShell(page).openGrow(id);
  await new AppShell(page).expectGrowHeading(state.names.grow);
});

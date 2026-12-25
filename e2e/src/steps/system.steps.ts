// System steps: ingress serving, grow-page resilience, the landing,
// locale and page layout. The mechanics stay here — routes, aborts,
// the German browser context, viewport and geometry measurements —
// while the features speak of growers, pages and surfaces. The shell
// interactions delegate to the AppShell page object; the one-off
// localized catalogue asserts stay inline (each fires once).

import { createBdd } from 'playwright-bdd';
import { expect, type Browser, type BrowserContext, type Page } from '@playwright/test';
import { createPlant, createSchedule, url } from '../helpers';
import { test, alias, seedGrow, type World } from './state';
import { AppShell } from '../pages/app-shell';
import { LayoutProbe } from '../pages/layout';

const { Given, Then, When } = createBdd(test);

// ── Ingress ─────────────────────────────────────────────────────────

Then('the shell points at the ingress base', async ({ page }: World) => {
  await new AppShell(page).expectIngressBase();
});

Then('the app itself has booted', async ({ page }: World) => {
  await new AppShell(page).expectBooted();
});

Then('the Grows link targets the ingress root', async ({ page }: World) => {
  await new AppShell(page).expectGrowsLinkTargetsIngressRoot();
});

Then('the wordmark links home inside the prefix', async ({ page }: World) => {
  await new AppShell(page).expectWordmarkLinksHome();
});

When('the grower follows the Grows link', async ({ page }: World) => {
  await new AppShell(page).followGrowsLink();
});

Then('the Grows page opens', async ({ page }: World) => {
  await new AppShell(page).expectGrowsPageOpen();
});

Then('the address bar stays inside the ingress prefix', async ({ page }: World) => {
  await new AppShell(page).expectAddressInsidePrefix();
});

When('the grower follows a deep link straight to the grow', async ({ page, state }: World) => {
  await new AppShell(page).openGrow(state.lastGrowId!);
});

Then("the grow's page loads under the ingress prefix", async ({ page, state }: World) => {
  await new AppShell(page).expectGrowHeading(state.names.grow);
});

// ── Grow page resilience ────────────────────────────────────────────

When("the grower opens the grow's page while one request fails", async ({ page, state }: World) => {
  await new AppShell(page).openGrowWhileStoryFails(state.lastGrowId!);
});

Then('the grow page still renders the grow and the plant', async ({ page, state }: World) => {
  const shell = new AppShell(page);
  await shell.expectGrowHeading(state.names.grow);
  await expect(page.getByRole('link', { name: state.names.plant, exact: true })).toBeVisible();
});

Then('the failure shows in the error banner', async ({ page }: World) => {
  await new AppShell(page).expectErrorBanner();
});

When('the failure is lifted and the grower reloads', async ({ page, state }: World) => {
  await new AppShell(page).healStoryAndReload(state.lastGrowId!);
});

Then('no error banner remains', async ({ page }: World) => {
  await new AppShell(page).expectNoErrorBanner();
});

Then('the grow page shows again', async ({ page, state }: World) => {
  await new AppShell(page).expectGrowHeading(state.names.grow);
});

// ── Landing ─────────────────────────────────────────────────────────

Given('another grow joined later', async ({ request, state }: World) => {
  // The spacing keeps the two grows' creation order unambiguous on
  // the wire.
  await new Promise((resolve) => setTimeout(resolve, 1_100));
  await seedGrow(request, state, 'laterGrow');
});

Then('every grow is listed on the landing', async ({ page, state }: World) => {
  const shell = new AppShell(page);
  await shell.expectGrowListed(state.names.laterGrow);
  await shell.expectGrowListed(state.names.grow);
});

Then("no grow's overview leaks onto the landing", async ({ page }: World) => {
  await new AppShell(page).expectNoOverviewLeak();
});

Then("the grow's overview renders", async ({ page }: World) => {
  await new AppShell(page).expectOverviewRendered();
});

Then('the grow is named on the page', async ({ page, state }: World) => {
  await new AppShell(page).expectTextVisible(state.names.grow);
});

// ── Locale: a German browser ────────────────────────────────────────
//
// The German scenarios need a genuinely German browser: the i18n
// context takes the browser step of the locale chain from the
// navigator (crates/leaflog-frontend/src/lib.rs LocaleChain), which
// only a context-level locale reaches — header rewrites never do.
// Each German scenario builds its own de-DE context; scenarios run
// strictly sequentially (workers: 1), so the next German Given finds
// the previous one finished and closes it.

let germanContext: BrowserContext | null = null;
let germanPage: Page | null = null;

const german = (): Page => {
  if (!germanPage) {
    throw new Error('the scenario must start with "the grower browses in German"');
  }
  return germanPage;
};

const germanShell = (): AppShell => new AppShell(german());

Given(
  'the grower browses in German',
  async ({ browser, baseURL }: World) => {
    if (germanContext) {
      await germanContext.close();
    }
    if (!baseURL) {
      throw new Error('the project must define baseURL for the German context');
    }
    germanContext = await browser.newContext({ baseURL, locale: 'de-DE' });
    germanPage = await germanContext.newPage();
  },
);

Given('the German instance has no grows', async () => {
  // The Grows page is the landing fallback for a grow-less instance
  // (nav rework 2026-11-22); sibling specs leave grows in the shared
  // throwaway DB, so pin the empty list to reach the empty banner,
  // then unpin it for the history surfaces, which only render once a
  // grow exists.
  await german().route('**/api/grows', (route) =>
    route.fulfill({ status: 200, contentType: 'application/json', body: '[]' }),
  );
});

Given('the instance has no grows', async ({ page }: World) => {
  // Same pin on the default (English) browser.
  await page.route('**/api/grows', (route) =>
    route.fulfill({ status: 200, contentType: 'application/json', body: '[]' }),
  );
});

When('the German-speaking grower opens the app', async () => {
  await german().goto(url('/'));
});

When("the German-speaking grower opens the grow's page", async ({ state }: World) => {
  await german().goto(url(`/grows/${state.lastGrowId}`));
});

When("the German-speaking grower opens the grow's edit page", async ({ state }: World) => {
  await german().goto(url(`/grows/${state.lastGrowId}/edit`));
});

When('the instance serves grows again and the German-speaking grower reopens the app', async () => {
  await german().unroute('**/api/grows');
  await german().goto(url('/'));
});

When('the instance serves grows again and the grower reopens the app', async ({ page }: World) => {
  await page.unroute('**/api/grows');
  await page.goto(url('/'));
});

Then('the navigation landmark names itself in German', async () => {
  await expect(germanShell().mainNav('Hauptnavigation')).toBeVisible();
});

Then('the navigation landmark names itself in English', async ({ page }: World) => {
  await expect(new AppShell(page).mainNav()).toBeVisible();
});

Then('the empty banner invites the first grow in German', async () => {
  await germanShell().expectEmptyInvitation('Noch keine Anbauten — starte deinen ersten.');
});

Then('the empty banner invites the first grow in English', async ({ page }: World) => {
  await new AppShell(page).expectEmptyInvitation('No grows yet — start your first one.');
});

Then('the footer stays local, versioned and alive', async () => {
  await germanShell().expectFooterAlive(/Läuft lokal in deiner Home Assistant/, 'Funktioniert');
});

Then('the footer stays local, versioned and healthy', async ({ page }: World) => {
  await new AppShell(page).expectFooterAlive(/Runs locally on your Home Assistant/, 'Healthy');
});

Then('no history dashboard renders without a grow', async () => {
  await germanShell().expectNoHistoryBand();
});

Then('the history dashboard needs a grow', async ({ page }: World) => {
  await new AppShell(page).expectNoHistoryBand();
});

Then('the history report names its accuracy in German', async () => {
  // Per-row accuracy terms and the keyed aggregate wording (catalog
  // history.*). The "nothing weighed" fallbacks only render on a
  // fresh instance and are pinned via their absence in the English
  // sweep below.
  const de = german();
  await expect(de.getByText('Plan-Genauigkeit').first()).toBeVisible();
  await expect(
    de.getByText('noch kein Flip und keine Ernte eingetragen').first(),
  ).toBeVisible();
});

Then('the yield tables carry German headings', async () => {
  const de = german();
  await expect(de.getByRole('heading', { name: 'Ertrag nach Sortenetikett' })).toBeVisible();
  await expect(de.getByRole('heading', { name: 'Ertrag nach Substrat' })).toBeVisible();
  await expect(de.getByRole('heading', { name: 'Ertrag nach Düngeplan' })).toBeVisible();
});

Then('the accuracy table counts in German', async () => {
  const shell = germanShell();
  await shell.expectColumnHeader('Nass (g)');
  await shell.expectColumnHeader('Anbauten');
});

Then('the history dashboard speaks German', async () => {
  // Scoped to the band, since a table header reuses the word
  // "Anbauten". The old 'Zurück zur Startseite' link is gone by
  // design: the Verlauf rework replaced the trailing link with the
  // dashboard band, and the header nav owns navigation now.
  await germanShell().expectBandTexts(['Anbauten', 'Ø Abweichung', 'Ertrag (trocken)']);
});

Then('none of the English surfaces render', async () => {
  const de = german();
  await expect(de.getByText(/Runs locally on your Home Assistant/)).toHaveCount(0);
  await expect(de.getByText(/no cloud, no telemetry/)).toHaveCount(0);
  await expect(de.getByText('Nothing weighed yet.')).toHaveCount(0);
});

Then('the history report names its accuracy in English', async ({ page }: World) => {
  await expect(page.getByText('Plan accuracy').first()).toBeVisible();
  await expect(page.getByText('no flip or harvest logged yet').first()).toBeVisible();
});

Then('the yield tables carry English headings', async ({ page }: World) => {
  await expect(page.getByRole('heading', { name: 'Yield by substrate' })).toBeVisible();
});

Then('the accuracy table counts in English', async ({ page }: World) => {
  const shell = new AppShell(page);
  await shell.expectColumnHeader('Wet g');
  await shell.expectColumnHeader('Grows');
});

Then('no German leaks through', async ({ page }: World) => {
  // Including the grow-less fallback lines this shared-DB run can
  // never render.
  await expect(page.getByRole('link', { name: 'Verlauf', exact: true })).toHaveCount(0);
  await expect(page.getByText('Noch nichts gewogen.')).toHaveCount(0);
  await expect(page.getByText(/Noch keine Anbauten/)).toHaveCount(0);
});

// Seeded surfaces, German.
Then('the bench bar names its sections in German', async () => {
  // Navigation labels (catalog nav.*): the bench bar carries the
  // sections — no Home link since the nav rework (the brand wordmark
  // is the home link), and the grows page and the history page are
  // one page under its German name.
  await germanShell().expectNavSections(['Verlauf', 'Düngepläne'], 'Hauptnavigation');
});

Then('the bench bar keeps no redundant sections', async () => {
  await germanShell().expectNavWithout(['Anbauten', 'Startseite'], 'Hauptnavigation');
});

Then('the page heading is the German Verlauf', async () => {
  // Page heading (catalog page.grows_heading).
  const shell = germanShell();
  await shell.expectPageHeading('Verlauf');
  await shell.expectNoPageHeading('Anbauten');
});

Then('the start action invites in German', async () => {
  // The page action (catalog grows.start_grow).
  await germanShell().expectStartAction('Anbau starten');
});

Then("the grow's card tells its story in German", async ({ state }: World) => {
  // The created grow's card carries the interpolated du-form
  // "started" phrasing (catalog grows.started). Scoped to the grow's
  // own card: earlier specs leave grows in the shared DB. The
  // enriched card renders the localized substrate and photoperiod
  // wording (catalog form.substrate_soil and form.photoperiodic) —
  // never the raw wire values.
  const shell = germanShell();
  await shell.expectCardLink(state.names.grow);
  await shell.expectCardStory(state.names.grow, {
    started: /Gestartet am \d{4}-\d{2}-\d{2}/,
    chips: ['Erde', 'Fotoperiodisch'],
  });
});

Then('the raw wire values stay hidden', async ({ state }: World) => {
  await germanShell().expectCardWithoutRawWire(state.names.grow);
});

Then('the page never reverts to English', async () => {
  // Nothing re-rendered English: the German page heading is still
  // there after the locale chain settled (the mock reports no HA
  // language, so the browser locale stands).
  await germanShell().expectNoPageHeading('Grows');
});

// Grow detail, German.
Then("the grow's own heading keeps its name", async ({ state }: World) => {
  // The grow's own h2 stays data.
  await germanShell().expectGrowHeading(state.names.grow);
});

Then('the phase badge counts the days in German', async () => {
  // Keyed phase badge beside the heading: phase name (catalog
  // phases.*) plus the German day count (catalog grow.day, singular
  // "Tag").
  await germanShell().expectPhaseBadge(/· Tag \d+$/);
});

Then('the phase coach greets in German', async () => {
  // Coach card heading (catalog env.coach_heading).
  await expect(germanShell().coachHeading(/Phasen-Coach/)).toBeVisible();
});

Then('the environment section speaks German', async () => {
  // Section heading and a group micro-label (catalog env.heading,
  // env.group_air).
  const shell = germanShell();
  await shell.expectPageHeading('Umwelt');
  await expect(german().getByText('Luft', { exact: true })).toBeVisible();
});

Then('the feeding schedule section speaks German', async () => {
  // Section heading (catalog grow.feed_schedule).
  await germanShell().expectPageHeading('Düngeplan');
});

Then('the timeline groups entries under German days', async () => {
  // Manual entries group under German day headings (catalog grow.day).
  await expect(german().locator('[data-testid="story-day"]').first()).toHaveText(/Tag \d+/);
});

Then('no heading drifts back to English', async () => {
  await germanShell().expectNoPageHeading('Environment');
});

// Grow edit form, German.
Then('the grow form speaks German', async () => {
  // Page heading plus keyed field labels and buttons (catalog form.*,
  // grows.save).
  const shell = germanShell();
  await expect(german().getByRole('heading', { name: 'Anbau bearbeiten' })).toBeVisible();
  await shell.expectLabel('Sortenetikett');
  await shell.expectButton('Speichern');
});

Then('the bindings grid speaks German', async () => {
  // Bindings grid (catalog binding.heading) and its German role
  // labels (catalog binding.role_temperature).
  const shell = germanShell();
  await expect(german().getByRole('heading', { name: 'Entitäts-Bindungen' })).toBeVisible();
  await expect(german().getByText('Temperatur', { exact: true })).toBeVisible();
});

Then('the light cycle editor speaks German', async () => {
  // Light cycle editor (catalog light_cycle.heading/lights_on).
  const shell = germanShell();
  await expect(german().getByRole('heading', { name: 'Lichtzyklus' })).toBeVisible();
  await shell.expectLabel('Licht-An-Zeit (lokal)');
});

Then('the danger zone warns in German', async () => {
  // Danger zone (catalog grow_edit.*).
  const shell = germanShell();
  await expect(german().getByRole('heading', { name: 'Gefahrenzone' })).toBeVisible();
  await shell.expectButton('Anbau löschen');
});

Then('no form label drifts back to English', async () => {
  await germanShell().expectNoLabel('Strain label');
});

// Seeded surfaces, English.
Then('the bench bar names its sections in English', async ({ page }: World) => {
  // The bench-bar nav (nav rework 2026-11-22) has no Home link;
  // assert the section links. The History link is gone: the Grows
  // page carries the history.
  const shell = new AppShell(page);
  await shell.expectNavSections(['Grows']);
  await shell.expectNavWithout(['History']);
});

Then('the page heading stays Grows', async ({ page }: World) => {
  await new AppShell(page).expectPageHeading('Grows');
});

Then('the start action invites in English', async ({ page }: World) => {
  await new AppShell(page).expectStartAction('Start a grow');
});

Then("the grow's card tells its story in English", async ({ page, state }: World) => {
  await new AppShell(page).expectCardStory(state.names.grow, {
    started: /Started \d{4}-\d{2}-\d{2}/,
  });
});

Then('nothing drifted to German', async ({ page }: World) => {
  await expect(page.getByRole('heading', { name: 'Anbauten' })).toHaveCount(0);
});

// ── Page layout ─────────────────────────────────────────────────────
//
// One walk per layout scenario collects the measurements; the
// following steps read them back. Scenarios run strictly
// sequentially (workers: 1) and the walk resets the stash, so
// nothing leaks between scenarios.

let probe: LayoutProbe | null = null;

const layout = (): LayoutProbe => {
  if (!probe) {
    probe = new LayoutProbe();
  }
  return probe;
};

Given('a grow with a plant and a feeding schedule', async ({ request, state }: World) => {
  const growId = await seedGrow(request, state, 'grow');
  state.names.plant = alias(state, 'plant');
  state.plants.plant = await createPlant(request, growId, state.names.plant);
  state.names.schedule = alias(state, 'schedule');
  state.schedules.schedule = await createSchedule(request, state.names.schedule);
});

Given('the grower works from a desktop window', async ({ page }: World) => {
  await layout().useViewport(page, 1280, 900);
});

Given('the grower works from a phone', async ({ page }: World) => {
  await layout().useViewport(page, 375, 900);
});

When('the grower walks every page', async ({ page, state }: World) => {
  await layout().walkAll(page, {
    growId: state.grows.grow!,
    plantId: state.plants.plant!,
    plantName: state.names.plant,
    scheduleId: state.schedules.schedule!,
    growName: state.names.grow,
  });
});

Then('each page keeps the shared inset', async () => {
  layout().expectSharedInset();
});

Then('each heading clears the bench bar by one step', async () => {
  layout().expectHeadingClearance();
});

Then('the first card keeps breathing room under the list action', async () => {
  layout().expectCardBreathingRoom();
});

Then("the quick add action matches the list action's height", async () => {
  layout().expectQuickAddMatchesListAction();
});

Then('the quick add action stays a comfortable touch target', async () => {
  layout().expectQuickAddTouchTarget();
});

Then("the new-schedule action matches the list action's height", async () => {
  layout().expectNewScheduleMatchesListAction();
});

// ── Phase coach typography ──────────────────────────────────────────

Given('a grow whose coach suggests three things', async ({ page, request, state }: World) => {
  await seedGrow(request, state, 'grow');
  // The canned coach payload: coded tips with empty titles — the app
  // renders its own copy for them.
  await page.route('**/api/grows/*/coach', (route) =>
    route.fulfill({
      json: {
        phase: 'vegetative',
        light_on: true,
        equipment_suggestions: [],
        tips: [
          { code: 'vpd_band', title: '', why: '' },
          { code: 'soil_wet_dry', title: '', why: '' },
          { code: 'coco_fertigate', title: '', why: '' },
        ],
      },
    }),
  );
});

When("the grower opens the grow's page", async ({ page, state }: World) => {
  await new AppShell(page).openGrow(state.lastGrowId!);
});

Then('the phase coach lists the three tips', async ({ page }: World) => {
  const shell = new AppShell(page);
  await expect(shell.coachHeading(/Phase coach/)).toBeVisible();
  const tips = shell.coachTips(/Phase coach/);
  await expect(tips).toHaveCount(3);
  await expect(tips.nth(0)).toContainText('Keep VPD');
  await expect(tips.nth(1)).toContainText('Water when the top');
  await expect(tips.nth(2).locator('p')).toContainText('In coco');
});

Then('the advice reads in regular body weight', async ({ page }: World) => {
  const tips = new AppShell(page).coachTips(/Phase coach/);
  for (const tip of await tips.all()) {
    await expect(tip.locator('span')).toHaveCSS('font-weight', '400');
  }
});

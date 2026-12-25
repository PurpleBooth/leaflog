// Per-scenario state shared by every step file.
//
// Each scenario gets a fresh state object, so aliases ("the grow",
// "the schedule") never leak between scenarios. Steps register what
// they created under a key; later steps resolve by that key.
//
// Every scenario dismisses onboarding via the API before it runs, so
// any feature is safe to run alone against a used database. The
// first-run wizard feature is tagged @onboarding and opts out: it
// needs the fresh-database wizard.

import { test as base } from 'playwright-bdd';
import { type APIRequestContext, type Browser, type Locator, type Page } from '@playwright/test';
import { createGrow, dismissOnboarding, uniqueName } from '../helpers';

export interface ScenarioState {
  /** Entity aliases: `grows['A']` is the id created for alias "A". */
  grows: Record<string, string>;
  schedules: Record<string, string>;
  plants: Record<string, string>;
  /** The most recently created grow id — "the grow" without a name. */
  lastGrowId: string | null;
  /** Unique names handed out this scenario, keyed by prefix. */
  names: Record<string, string>;
  /** Collected dialog messages (native confirm/beforeunload). */
  dialogs: string[];
  /** Locator of whatever the last create-step left behind, for the
   * "survives a reload" steps. */
  lastReloadable: (() => Locator) | null;
  /** The photo note's date (04-photos), YYYY-MM-DD. */
  noteDate: string | null;
  /** The date a photo is captured into (04-photos), YYYY-MM-DD. */
  captureDate: string | null;
  /** The history-fetch route glob a scenario reroutes (08-env-strip). */
  historyRoute: string | null;
  /** The light's observed night-block count (22-night-shading). */
  observedNights: number | null;
  /** What the index fetch returned (platform checks). */
  shell: ShellFetch | null;
}

/** What the shell (index HTML) fetch returned, hashed asset names
 *  included — Trunk's `{:x}` seahash runs 1–16 hex digits, `_bg`
 *  assets exist too. */
export interface ShellFetch {
  status: number;
  cacheControl: string;
  hashed: string[];
}

export type World = {
  page: Page;
  request: APIRequestContext;
  /** Playwright's built-in browser fixture (German-locale contexts). */
  browser: Browser;
  /** The project's baseURL; set in playwright.config.ts. */
  baseURL: string | undefined;
  state: ScenarioState;
};

export const test = base.extend<{ state: ScenarioState }>({
  state: [
    async ({ playwright }, use, testInfo) => {
      if (!testInfo.tags.includes('@onboarding')) {
        const ctx = await playwright.request.newContext();
        await dismissOnboarding(ctx);
        await ctx.dispose();
      }
      await use({
        grows: {},
        schedules: {},
        plants: {},
        lastGrowId: null,
        names: {},
        dialogs: [],
        lastReloadable: null,
        noteDate: null,
        captureDate: null,
        historyRoute: null,
        observedNights: null,
        shell: null,
      });
    },
    { auto: true },
  ],
});

/** A unique name for one scenario; the same alias repeats the same name. */
export function alias(state: ScenarioState, prefix: string): string {
  state.names[prefix] ??= uniqueName(prefix);
  return state.names[prefix];
}

/** Creates a grow, remembers it under the alias, returns its id. */
export async function seedGrow(
  request: APIRequestContext,
  state: ScenarioState,
  aliasKey: string,
  overrides: Record<string, unknown> = {},
): Promise<string> {
  const name = alias(state, aliasKey);
  const id = await createGrow(request, name, overrides);
  state.grows[aliasKey] = id;
  state.lastGrowId = id;
  return id;
}

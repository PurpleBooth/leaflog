# Leaflog e2e

Playwright end-to-end tests for the Leptos frontend, run against the
same stack shape as `just dev`: backend + mock Supervisor + the built
frontend `dist/`, under a fixed simulated ingress prefix
(`/api/hassio_ingress/e2e`) with a throwaway SQLite database.

## Run

```sh
just e2e           # container gate: builds the frontend, starts the
                   # stack, runs the suite
```

`just e2e` drives the Dagger pipeline (`leaflog-ci e2e`): the build,
the mock Supervisor and the backend run as Dagger services, Playwright
and Chromium run in a pinned container, and failures retry once. On
failure the report lands in `e2e/playwright-report/` — view it with
`npx playwright show-report e2e/playwright-report` from `e2e/` (needs
`just e2e-install` once per machine).

## Layout and rules

The suite is Gherkin (playwright-bdd): `features/*.feature` describe
behaviour in grower language, `src/steps/*.ts` bind the phrases, and
`src/pages/*.ts` own the locators, actions and observations behind
them. `npx bddgen` compiles the features into `.features-gen/` at run
time — never edit those files, and never let a step phrase leak
implementation detail (the litmus: would the wording still make sense
if the implementation changed?).

- One shared backend and database per run: `workers: 1`, and the
  numeric feature prefixes order the run (`01-onboarding` first). The
  onboarding feature clears its own state (Given a fresh install), so
  a reused stack from a previous run is safe.
- Every navigation and API call goes through `url()` in `src/helpers.ts`
  so nothing ever bypasses the ingress prefix.
- Every form case arms `armNoReloadGuard` before submit and calls
  `expectNoReload` after: a native form submit reloads the page and
  loses the marker — exactly the native-submit-reload bug class. It then reloads and
  asserts the data persisted.
- **New form in the app ⇒ new case in `features/02-forms.feature`.**
- Tooling only: Node lives in this directory and in CI, never in the
  shipped image.

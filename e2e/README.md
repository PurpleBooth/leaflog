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

- One shared backend and database per run: `workers: 1`, and the
  numeric file prefixes order the specs (`01-onboarding` runs on the
  fresh DB and dismisses the wizard for the rest). A failed run needs a
  fresh `just e2e` for the onboarding spec; CI retries everything.
- Every navigation and API call goes through `url()` in `src/helpers.ts`
  so nothing ever bypasses the ingress prefix.
- Every form case arms `armNoReloadGuard` before submit and calls
  `expectNoReload` after: a native form submit reloads the page and
  loses the marker — exactly the native-submit-reload bug class. It then reloads and
  asserts the data persisted.
- **New form in the app ⇒ new case in `src/02-forms.spec.ts`.**
- Tooling only: Node lives in this directory and in CI, never in the
  shipped image.

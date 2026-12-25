Feature: Asset caching
  The app names its bundles after a content hash, so a hashed name
  can never change meaning and may be cached forever. Everything
  else — the app shell, echarts.js — keeps its name across releases,
  so it must be revalidated instead.

  Scenario: Hashed bundles cache forever, stable names revalidate
    When the browser fetches the app shell
    Then the shell arrives fresh, never from a cache
    And the shell names at least its script and stylesheet by hash
    And every hashed asset is cached forever
    And a stable script name from the same bundle is revalidated instead

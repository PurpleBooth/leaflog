Feature: Home Assistant ingress
  The app lives entirely under the Home Assistant ingress prefix:
  the served shell names it, every link keeps it, and deep links
  load the app under it.

  Scenario: The served shell carries the runtime ingress base
    When the grower opens the app
    Then the shell points at the ingress base
    And the app itself has booted

  Scenario: Navigation stays inside the ingress prefix
    When the grower opens the app
    Then the Grows link targets the ingress root
    And the wordmark links home inside the prefix
    When the grower follows the Grows link
    Then the Grows page opens
    And the address bar stays inside the ingress prefix

  Scenario: A deep link loads a grow under the ingress prefix
    Given a grow
    When the grower follows a deep link straight to the grow
    Then the grow's page loads under the ingress prefix

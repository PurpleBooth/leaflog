Feature: Language
  The mock Supervisor reports no Home Assistant language, so the
  locale chain's browser step decides: a German-forced browser sees
  the seeded catalog strings in German, and the default browser
  keeps English. Backend-driven German (the HA language step of the
  chain) is covered by the backend integration tests; unseeded
  strings stay English at this stage.

  Scenario: A German browser reads the seeded strings in German
    Given the grower browses in German
    And a grow
    When the German-speaking grower opens the app
    Then the bench bar names its sections in German
    And the bench bar keeps no redundant sections
    And the page heading is the German Verlauf
    And the start action invites in German
    And the grow's card tells its story in German
    And the raw wire values stay hidden
    And the page never reverts to English

  Scenario: A German browser reads the grow detail in German
    Given the grower browses in German
    And a grow on a feeding schedule with a watering
    When the German-speaking grower opens the grow's page
    Then the grow's own heading keeps its name
    And the phase badge counts the days in German
    And the phase coach greets in German
    And the environment section speaks German
    And the feeding schedule section speaks German
    And the timeline groups entries under German days
    And no heading drifts back to English

  Scenario: A German browser reads every swept surface in German
    Given the grower browses in German
    And the German instance has no grows
    When the German-speaking grower opens the app
    Then the navigation landmark names itself in German
    And the empty banner invites the first grow in German
    And the footer stays local, versioned and alive
    And no history dashboard renders without a grow
    When the instance serves grows again and the German-speaking grower reopens the app
    Then the history report names its accuracy in German
    And the yield tables carry German headings
    And the accuracy table counts in German
    And the history dashboard speaks German
    And none of the English surfaces render

  Scenario: The grow edit form speaks German
    Given the grower browses in German
    And a grow
    When the German-speaking grower opens the grow's edit page
    Then the grow form speaks German
    And the bindings grid speaks German
    And the light cycle editor speaks German
    And the danger zone warns in German
    And no form label drifts back to English

  Scenario: The default browser keeps the seeded strings English
    Given a grow
    When the grower opens the app
    Then the bench bar names its sections in English
    And the page heading stays Grows
    And the start action invites in English
    And the grow's card tells its story in English
    And nothing drifted to German

  Scenario: The default browser keeps every swept surface English
    Given the instance has no grows
    When the grower opens the app
    Then the navigation landmark names itself in English
    And the empty banner invites the first grow in English
    And the footer stays local, versioned and healthy
    And the history dashboard needs a grow
    When the instance serves grows again and the grower reopens the app
    Then the history report names its accuracy in English
    And the yield tables carry English headings
    And the accuracy table counts in English
    And no German leaks through

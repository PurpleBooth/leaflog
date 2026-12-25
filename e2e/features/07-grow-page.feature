Feature: The readings strip
  A grow whose every binding is available never shows a dead-binding
  warning mark in its readings strip — neither while the environment
  snapshot is still loading nor after it lands.

  Scenario: Healthy bindings show no dead-binding marks
    Given a grow with live temperature and humidity sensors bound
    When the grower opens the grow's page
    Then the grow's page loads under the ingress prefix
    And no dead-binding mark shows while the snapshot is in flight
    And the humidity band footnote completes the strip
    And no dead-binding mark shows once the snapshot has landed
    And the strip reads the temperature in the grower's unit

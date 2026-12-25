Feature: Stepped target bands
  The VPD chart's target band steps between a day range and a night
  range: with the Light Cycle when no light is bound, with the bound
  light's real on/off history when one is. The temperature band is
  flat and CO₂ stays bare, so VPD carries the stepping contract.

  Scenario: The band steps with the day and night phases
    Given a germinating grow three days along
    And a twelve-hour Light Cycle starting at eight
    Then the day and night segments alternate across the window
    And each day or night segment keeps its germination range
    And the chart draws the cycle's steps as separate regions

  Scenario: The band steps with the bound light's on/off history
    Given a germinating grow three days along with a bound light
    And an always-on Light Cycle starting at six
    Then the light's dark stretches split the always-on schedule
    And every segment keeps its day or its night range
    And the chart draws the fixture's steps as separate regions

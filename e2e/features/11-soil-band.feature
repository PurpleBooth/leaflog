Feature: The soil moisture band
  The soil moisture chart card carries the band preset editor: the
  grower tunes the target range, it persists under settings, and it
  resets back to the sourced default.

  Scenario: The soil band saves, persists and resets
    Given a grow with the soil moisture sensor bound
    When the grower looks at the soil moisture chart
    And the grower widens the band to 25–45 %
    Then the preset keeps the widened range
    And the widened range survives a reload
    When the grower calls the band back to its default
    Then the override is gone and the default stands

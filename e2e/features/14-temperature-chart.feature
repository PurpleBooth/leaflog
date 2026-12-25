Feature: Temperature history
  A bound temperature sensor draws its history on the grow's chart
  card: a value axis named in the grower's unit, time ticks, and a
  hover tooltip. The grow's tolerances shade the target band behind
  the line.

  Scenario: The chart answers a hover
    Given a grow with a bound temperature sensor and a few readings
    When the grower looks at the temperature chart
    Then the axis names the grower's unit
    And the line is drawn
    And hovering the chart reveals the reading with its time

  Scenario: The target band follows the grow's tolerances
    Given a grow with a bound temperature sensor and a reading
    When the grower looks at the temperature chart
    Then the tolerance band spans the day flat
    And a heat-sensitive grow pulls the band's ceiling down

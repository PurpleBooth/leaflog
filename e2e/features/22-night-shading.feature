Feature: Night shading
  Every chart wears a Day/Night strip along its time axis: the bound
  light's observed history when a light entity is bound, the Light
  Cycle schedule otherwise — on the Air and the Root zone charts
  alike. The standalone Light card is gone; Light Cycle edits reach
  the strip on the next page load.

  Scenario: A bound light lays its observed nights into every strip
    Given a grow with the air and soil sensors live
    When the grower looks at the temperature chart
    Then the strip holds the light's observed dark stretches
    And every night block is a slim lane under the axis
    When the grower looks at the soil moisture chart
    Then the root zone's strip carries the same nights
    And no standalone light chart renders anymore

  Scenario: An unbound light shades the Light Cycle, and edits reach the next load
    Given a grow a week old with only a thermometer bound
    And a twelve-hour Light Cycle starting at six
    When the grower looks at the temperature chart
    Then the cycle lays a night into every day of the week window
    When the Light Cycle turns always-on
    Then the strip empties on the next load
    When the Light Cycle returns to twelve hours
    Then the nights return with it

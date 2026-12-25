Feature: Environment charts
  Every bound environment role draws its history through the shared
  chart seam: a value axis named with the role's unit, time ticks,
  and a hover tooltip with value and UTC time. A role left unbound
  renders no card at all, and the CO₂ chart stays bare — a line and
  its axis, no target band.

  Scenario: Bound charts answer a hover; the unbound role stays hidden
    Given a grow with its air and soil sensors bound and capturing
    When the grower looks at the humidity chart
    Then the humidity axis speaks in percent
    And hovering the humidity chart reveals mean and raw readings with their time
    And the humidity line is drawn
    And no tooltip ever names a synthetic series
    When the grower looks at the VPD chart
    Then the VPD axis speaks in kilopascals
    And hovering the VPD chart reveals the mean reading with its time
    When the grower looks at the soil moisture chart
    Then the soil moisture axis speaks in percent
    And hovering the soil moisture chart reveals its reading with its time
    And the band editor shares the soil card
    And the unbound CO₂ role renders no card at all

  Scenario: The CO₂ chart stays bare
    Given a grow with a bound CO₂ sensor and a reading
    Then the CO₂ history carries no band
    And the CO₂ chart shades nothing behind its line

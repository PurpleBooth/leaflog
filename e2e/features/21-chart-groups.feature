Feature: Chart groups
  The history charts group under Air and Root zone micro-label
  headers at compact heights — one column on phones, pairs on wide
  screens. Every mounted chart joins one crosshair group: a hover on
  any chart moves every tooltip to the same shared timestamp.

  Scenario: The charts group under Air and Root zone
    Given a grow with the air and soil sensors live
    When the grower looks at the temperature chart
    And the grower looks at the soil moisture chart
    Then one Air and one Root zone label lead the groups
    And Air's charts sit between the two labels
    And the card titles step beneath their group label
    And no standalone light chart renders anymore
    And the unbound CO₂ chart joins neither group

  Scenario: One hover moves every chart to the same timestamp
    Given a grow with its air and soil sensors bound and capturing
    When the grower looks at the temperature chart
    And the grower looks at the soil moisture chart
    And the grower rests the pointer on the temperature chart
    Then every chart's tooltip wakes
    And each tooltip speaks its role's unit
    And all three tooltips share one timestamp
    When the grower rests the pointer on the soil moisture chart
    Then the air charts follow with the same timestamp

  Scenario: The charts pair two-up wide and stack one-up narrow
    Given a grow with the air and soil sensors live
    When the grower looks at the temperature chart
    Then the charts stand at the compact instrument height
    And humidity sits beside temperature on the same row
    When the window narrows to a phone
    Then the charts keep their compact height
    And humidity stacks under temperature

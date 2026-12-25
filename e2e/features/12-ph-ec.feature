Feature: pH and EC history
  Feed entries carry input and runoff measurements: they plot as
  scatter dots in two distinct colours, on a value axis named with
  the role's unit, with a hover tooltip naming both readings. A grow
  with no entries renders no pH or EC card at all — hidden cards are
  the unbound state, never a dead binding.

  Scenario: A feed entry plots input and runoff on both charts
    Given a grow with a feed entry carrying pH and EC measurements
    When the grower looks at the pH chart
    Then the pH chart draws input and runoff dots in two colours
    And the pH axis names its dimensionless scale
    And hovering the pH chart names both readings with their time
    When the grower looks at the EC chart
    Then the EC chart draws input and runoff dots in two colours
    And the EC axis speaks in microsiemens per centimetre
    And hovering the EC chart names both readings with their time

  Scenario: A grow without feed entries renders no pH or EC card
    Given a grow without any feed entries
    When the grower opens its dashboard
    Then no pH or EC card renders

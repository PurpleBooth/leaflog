Feature: The phase badge
  The overview badge shows the current phase beside the Day count —
  one continuous count per grow, never reset by a phase transition.
  The timeline reads the same count.

  Scenario: The badge counts the grow's days
    Given a grow started five days ago
    When the grower opens the grow's page
    Then the badge shows the current phase and the forecast's day count

  Scenario: A phase flip moves the label, the Day count keeps counting
    Given a grow started ten days ago
    When the grower opens the grow's page
    And the grower flips the grow to Flowering three days ago
    Then the badge names Flowering with the continuous day count
    And the timeline places the flip on the day it happened

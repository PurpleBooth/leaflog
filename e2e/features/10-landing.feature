Feature: The landing
  The landing is the Grows page: every grow's card, the newest
  first, with no single grow's overview. Deep links keep opening
  the overview they point at.

  Scenario: The landing lists every grow without a single overview
    Given a grow
    And another grow joined later
    When the grower opens the app
    Then every grow is listed on the landing
    And no grow's overview leaks onto the landing

  Scenario: A deep link still opens the grow's overview
    Given a grow
    When the grower follows a deep link straight to the grow
    Then the grow's overview renders
    And the grow is named on the page

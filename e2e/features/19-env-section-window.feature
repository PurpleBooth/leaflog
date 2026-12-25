Feature: The environment section's history window
  One segmented control in the section header picks the window every
  history chart shows. It starts at a week on a first visit, and the
  choice follows the grower to the next one; the cards themselves
  carry no window controls.

  Scenario: One Environment section holds the tiles and the charts, above the Forecast
    Given a grow with a feeding schedule, live sensors and a logged history
    When the grower opens the grow page
    Then the section is called Environment, with no separate History heading
    And the live tiles sit inside the section above the first chart
    And Environment is followed by Forecast, the feeding schedule and the grow story

  Scenario: The shared control starts at a week and drives every chart card
    Given a grow with live sensors and a logged history
    When the grower opens the grow page
    Then the control offers three windows with a week active
    And no chart card carries a window control of its own
    When the grower narrows the window to a day, every chart refetching
    And the control shows the day as active
    And no chart card carries a window control of its own

  Scenario: The chosen window follows the grower to the next visit
    Given a grow with live sensors and a logged history
    When the grower opens the grow page
    And the grower widens the window to a month
    Then the choice is remembered under the app's own key
    When the grower visits the page again
    Then the next visit opens with the month window
    And no chart card carries a window control of its own

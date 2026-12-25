Feature: The quick add bar
  The grow page keeps a compact quick add bar at hand: four direct
  taps open their entry form straight away, More… opens the full
  menu, a second entry starts from the last one, and on a phone the
  bar docks to the bottom edge.

  Scenario: The four direct taps open the form, More… opens the menu
    Given a grow page
    Then the bar lines up Water, Feed, Photo, Note and More…, each with its icon
    And More… promises a dialog, closed for now
    When the grower tries each of the four quick actions in turn, each opening its form on its date
    When the grower opens the quick add menu
    Then the entry menu shows every action group with its heading

  Scenario: A second watering starts from the last one
    Given a grow page with nothing remembered
    When the grower taps Water from the bar
    Then the watering form starts empty
    When the grower logs 250 ml at pH 6.2 from the form
    Then the timeline shows exactly one watering
    And the save never reloads the page
    When the grower taps Water from the bar
    Then the form resumes the last watering
    When the grower logs it as is
    Then the timeline shows two waterings
    When the grower returns after a reload and taps Water from the bar
    Then the form still starts from 250 ml
    When the grower taps Feed from the bar
    Then the feed form starts empty

  Scenario: On a phone the bar docks to the bottom edge
    Given a grow page on a phone
    Then the bar spans the screen edge to edge, pinned to the bottom
    And the bar lines up Water, Feed, Photo, Note and More…, each with its icon
    And every bar segment is a comfortable touch target
    And the bar stays pinned while the grower scrolls
    When the grower taps Note from the bar
    Then the note form opens, focused
    When the grower opens the quick add menu
    And the grower closes the menu
    And the grower moves to a desktop screen
    Then the bar sits at the top of the page

Feature: Root zone charts load lazily
  The Root zone group waits below the fold: its charts mount on the
  first scroll into view — one history fetch per role, never a loop
  on repeated intersections. A bound role whose window holds no
  readings says so with the inline hint instead of drawing silence.

  Scenario: Root zone charts fetch exactly once, on the first scroll into view
    Given a grow whose Root zone roles are all bound and fed
    When the grower opens the grow page on a phone
    Then the Root zone group waits below the fold, having fetched nothing
    When the grower scrolls into the Root zone group
    Then every Root zone chart mounts and fetches exactly once
    When the grower wanders away and back
    Then the charts fetch nothing more
    When the grower switches the history window to 24 hours
    Then each chart re-fetches exactly once, then settles

  Scenario: A bound role with an empty window says so with the inline hint
    Given a grow whose only feed entry sits outside the day window
    When the grower looks at the Root zone charts
    Then the pH and EC cards render the week's entries
    When the grower switches the history window to 24 hours
    Then the pH and EC cards say they have no feed entries in this window
    And an unbound role shows neither chart nor hint

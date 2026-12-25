Feature: Sparklines on the grows cards
  A running grow's card carries one sparkline per charted role under
  its facts — captioned with the role, with a hairline Day/Night
  strip at the foot, and no axes, grid or legend. Hovering tells the
  day's story like the role charts do. The grow page's environment
  strip carries none.

  Scenario: A running grow's card carries a sparkline per charted role
    Given a running grow with bound sensors and a reference reading
    When the grower opens the app
    Then the grow's card carries one sparkline per charted role
    When the grower hovers a sparkline
    Then the card tells the day's story
    When the grower visits the grow's page
    Then the environment strip carries no sparkline

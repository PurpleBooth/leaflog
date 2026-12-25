Feature: The phase picker
  The quick add menu's Set phase card records the phase the grower
  picks as the transition event it maps to: a Flowering pick is a
  flip on a photoperiod grow and a phase change on an autoflower,
  and a Drying pick is the harvest.

  Scenario: A flowering pick on a photoperiod grow records the flip
    Given a grow page
    When the grower opens the quick add menu
    And the grower picks Set phase from the menu
    And the grower records the Flowering phase
    Then the save never reloads the page
    And the timeline shows the flip
    And the flip survives a reload

  Scenario: A flowering pick on an autoflower records a phase change
    Given an autoflower grow page
    When the grower opens the quick add menu
    And the grower picks Set phase from the menu
    And the grower records the Flowering phase
    Then the save never reloads the page
    And the timeline shows a phase change

  Scenario: A drying pick records the harvest
    Given a grow page
    When the grower opens the quick add menu
    And the grower picks Set phase from the menu
    And the grower records the Drying phase
    Then the save never reloads the page
    And the timeline shows the harvest

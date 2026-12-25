Feature: Forms
  Every form in the app submits without a page reload and its result
  persists.

  Scenario: Starting a grow from the Grows page
    When the grower starts a grow from the Grows page
    Then the grow card appears on the Grows page
    And the card names the substrate in the grower's words
    And the save never reloads the page
    And the card survives a reload

  Scenario: Renaming a grow from its edit page
    Given a grow
    When the grower renames the grow
    Then the grow page shows the new name
    And the save never reloads the page
    And the name survives a reload

  Scenario: Advanced grow settings persist
    Given a grow
    When the grower tunes the advanced settings
    Then the grow keeps every tuning
    And the edit form shows them again after a reload

  Scenario: The strain label joins the grow header
    Given a grow labelled with a strain
    Then the label shows beside the medium in the header
    And the Edit control sits right of the label
    And the label survives a reload

  Scenario: An unlabelled grow shows no placeholder
    Given a grow without a strain label
    Then the header shows only the medium and phase badges

  Scenario: The quick add menu groups every action
    Given a grow page
    When the grower opens the quick add menu
    Then every action sits in its labelled group with an icon
    And each action is a comfortable touch target
    And the keyboard opens, walks and closes the menu

  Scenario: Logging a watering from the quick add
    Given a grow page
    When the grower logs a watering of 250 ml from the quick add
    Then the timeline shows the watering
    And the save never reloads the page
    And the watering survives a reload

  Scenario: Quick add remembers recent picks
    Given a grow page with nothing remembered
    When the grower opens the quick add menu
    Then no recents lead the menu
    When the grower picks Water and then Feed from the menu
    And opens the quick add menu again
    Then the recents lead with Feed, then Water
    When the grower logs a feed of 250 ml from the recents
    Then the timeline shows the feed
    And the save never reloads the page
    And the recents survive a reload

  Scenario: A grower on imperial units weighs harvest in ounces
    Given a plant on a grow
    And the app set to imperial units
    When the grower records a wet weight of 2.5 oz
    Then the plant shows 2.50 oz
    And the wire truth is 70.8738 grams
    And metric shows 71 g after a reload

  Scenario: Recording plant weights in grams
    Given a plant on a grow
    When the grower records a wet weight of 120 g
    Then the plant shows 120 g
    And the save never reloads the page
    And the weight survives a reload

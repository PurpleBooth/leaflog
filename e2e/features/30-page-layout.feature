Feature: Page layout
  Every route shares the same page inset, list page actions keep
  their size, and the first card keeps the same breathing room
  above it.

  Scenario: The page template keeps its shape on a desktop
    Given a grow with a plant and a feeding schedule
    And the grower works from a desktop window
    When the grower walks every page
    Then each page keeps the shared inset
    And each heading clears the bench bar by one step
    And the first card keeps breathing room under the list action
    And the quick add action matches the list action's height
    And the new-schedule action matches the list action's height

  Scenario: The page template keeps its shape on a phone
    Given a grow with a plant and a feeding schedule
    And the grower works from a phone
    When the grower walks every page
    Then each page keeps the shared inset
    And each heading clears the bench bar by one step
    And the first card keeps breathing room under the list action
    And the quick add action stays a comfortable touch target

  Scenario: The phase coach advice reads in regular body weight
    Given a grow whose coach suggests three things
    When the grower opens the grow's page
    Then the phase coach lists the three tips
    And the advice reads in regular body weight

  Scenario: An empty schedule library keeps the page's shape
    Given no feeding schedules exist
    When the grower opens the Feeding schedules page
    Then the new-schedule action stays small
    And the page keeps the shared inset
    And the empty card sits a step below the page top

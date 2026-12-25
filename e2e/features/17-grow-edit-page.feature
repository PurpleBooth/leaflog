Feature: The grow edit page
  The edit page is the single home for grow configuration: the grow
  form with its Advanced disclosure, the Entity bindings for all
  seven roles, the Light Cycle editor and the delete danger zone.
  Saving or deleting returns to the overview, and the overview itself
  renders none of the old configuration surfaces.

  Background:
    Given a grow

  Scenario: The edit page opens from its deep link
    When the grower opens the grow's edit page
    Then the edit form is prefilled with the grow's stored name
    And a reload of the deep link lands on the edit page again

  Scenario: The header's Edit control leads to the edit page
    When the grower opens the grow's page
    And the grower follows the header's Edit control
    Then the edit form is prefilled with the grow's stored name

  Scenario: The edit page hosts the grow form, every binding role and the light cycle
    When the grower opens the grow's edit page
    Then the edit form is prefilled with the grow's stored name
    And the edit form hides its advanced settings until asked
    And every binding role offers its picker
    And the light cycle editor is on the page

  Scenario: Saving returns to the overview with the updated values
    When the grower opens the grow's edit page
    And the grower edits the grow's name on the edit page and saves
    Then the grower lands back on the grow's page
    And the grow page shows the new name
    And the save never reloads the page
    And the grow's stored name is the new one

  Scenario: A binding pick saves immediately
    When the grower opens the grow's edit page
    And the grower binds the temperature sensor to the grow
    Then the binding is saved straight away
    And the pick survives a reload of the edit page
    When the grower unbinds the temperature sensor
    Then the binding is gone again

  Scenario: Deleting a grow from the danger zone returns to the Grows page
    When the grower opens the grow's edit page
    And the grower deletes the grow and confirms
    Then the Grows page opens at the root address
    And the deleted grow is gone for good

  Scenario: Dismissing the delete confirmation keeps the grow
    When the grower opens the grow's edit page
    And the grower deletes the grow but backs out
    Then the grower stays on the edit page
    And the grow still exists

  Scenario: A clean form leaves without being asked
    When the grower opens the grow's edit page
    And the grower leaves for the Grows page without editing anything
    Then the Grows page opens at the root address

  Scenario: Abandoning unsaved edits asks first, and staying keeps them
    When the grower opens the grow's edit page
    And the grower edits the grow's name without saving
    And the grower leaves for the Grows page and chooses to stay
    Then the app asks about the unsaved changes
    And the grower stays on the edit page
    And the edit form still holds the unsaved name
    And the grow's stored name is still the old one

  Scenario: Abandoning unsaved edits can be confirmed, leaving them behind
    When the grower opens the grow's edit page
    And the grower edits the grow's name without saving
    And the grower leaves for the Grows page and confirms leaving
    Then the app asks about the unsaved changes
    And the Grows page opens at the root address
    And the grow's stored name is still the old one

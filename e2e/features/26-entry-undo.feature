Feature: Undoing timeline entries
  Deleting a timeline row needs no confirmation: the entry leaves and
  an undo banner rises. Undo brings the entry back, and letting the
  8 s window lapse keeps the entry deleted.

  Background:
    Given a grow with a 250 ml and a 180 ml watering on its timeline

  Scenario: Undoing a deletion brings the entry back
    When the grower opens the grow's page
    And the grower deletes the 250 ml watering
    Then the undo banner rises
    And the 250 ml watering leaves the timeline
    When the grower undoes the deletion
    Then the banner clears
    And the 250 ml watering is back on the timeline
    And the restored entry is a fresh copy of the deleted one

  Scenario: Letting the undo window lapse keeps the entry deleted
    When the grower opens the grow's page
    And the grower deletes the 180 ml watering
    Then the undo banner rises
    And the 180 ml watering leaves the timeline
    When the grower lets the undo window lapse
    Then the 180 ml watering stays deleted
    And the timeline keeps only the 250 ml watering

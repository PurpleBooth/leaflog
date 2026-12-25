Feature: Photos
  A photograph belongs to the grow story. The quick add saves one to
  the timeline, and a day card can take an independent photo with
  its own capture date and plant associations.

  Scenario: A photo from the quick add lands in the story and survives a reload
    Given a grow
    When the grower adds a photo from the quick add
    Then the timeline notes the photo
    And the story shows the photograph
    And the photograph really loaded from the backend
    And the photo survives a reload

  Scenario: A photo dated before the grow keeps its own capture date and plant
    Given a grow with a plant and a seed note two days ago
    When the grower takes a photo from the note's day card
    And dates the photo nine days back and attributes it to the plant
    And the grower uploads the photo
    Then the photo waits beyond the recent days
    When the grower loads the older days
    Then the photo appears under its capture date
    And the upload landed without logging a timeline action

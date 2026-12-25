Feature: The forecast
  The grow page draws the season as a gantt: phase bars in a track
  area beside their labels, and a today marker. The marker must sit
  in the track area — past the phase-label gutter — at the day-count
  percentage of the track width, aligned with the bars.

  Scenario: The today marker sits in the track area, past the label gutter
    Given a grow started about ten days ago
    When the grower opens the grow's forecast
    Then the forecast is drawn with a today marker
    And the marker sits past the label gutter, not inside it
    And the marker sits inside the track area with the bars
    And the forecast never reloads the page

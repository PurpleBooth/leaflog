Feature: The verification sweep
  The shared history window, the marker ticks, the night shading and
  the target bands stay quiet together: ticks stay single-glyph
  across window switches, a window switch re-uses the chart's svg
  root instead of tearing it down, and the section stays visually
  quiet across viewport, colour scheme, markers and windows.

  Scenario: Marker ticks stay single-glyph and the chart survives window switches
    Given a grow exercising every layer of the section
    When the grower studies the history section
    Then each window switch keeps one glyph per event on a surviving chart
    And the markers switch clears and restores every tick cleanly

  Scenario: The section stays visually quiet across the sweep
    Given a grow exercising every layer of the section
    When the reviewer sweeps viewports, colour schemes, markers and windows
    Then every pass leaves one quiet picture behind

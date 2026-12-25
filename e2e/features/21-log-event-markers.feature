Feature: Log-event markers
  The history response carries the role-relevant action-log events
  inside the window as markers: every chart draws them as quiet
  vertical ticks near the axis floor, the tooltip names the event
  instead of a reading, and one Markers switch in the section header
  hides and shows every chart's ticks at once.

  Scenario: Each role's markers carry only its own in-window events
    Given a grow with a handful of logged events
    Then the root zone's markers list its watering trio, oldest first
    And the air markers list the phase pick and the lights event
    And the week window reaches back to the older watering
    And the light role carries no markers at all

  Scenario: Marker ticks draw, hide behind the switch and name the event
    Given a grow with live temperature and soil moisture bindings and logged events
    When the grower studies the charts on the 24-hour window
    Then each zone's chart ticks its own logged events
    When the grower switches the markers off
    Then every chart's ticks disappear at once
    When the grower switches the markers back on and points at the tick
    Then the tooltip names the lights event, not a reading

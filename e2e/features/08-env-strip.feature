Feature: The environment strip
  A grow's five live readings — Temp, RH, VPD, CO₂ and soil
  moisture — share one strip that spans the container: one row on a
  desktop, two columns on a phone, a single column on a very narrow
  screen, and never a sideways spill. The CO₂ and soil tiles stay
  present even while their roles are unbound, reading "—". The RH
  window rides under the RH tile as a band footnote, the way the VPD
  band rides under VPD.

  Scenario: The strip spans the container on a desktop screen
    Given a grow with live temperature and humidity sensors
    When the grower opens the grow page
    Then the RH band footnote rides under the strip
    And the five tiles share one full-width row

  Scenario: The strip wraps to two columns on a phone
    Given a grow with live temperature and humidity sensors
    When the grower opens the grow page
    And the grower narrows the screen to a phone
    Then the RH band footnote rides under the strip
    And the page never spills sideways
    And the tiles sit two per row

  Scenario: The strip folds to a single column on a very narrow screen
    Given a grow with live temperature and humidity sensors
    When the grower opens the grow page
    And the grower narrows the screen as far as it goes
    Then the RH band footnote rides under the strip
    And the page never spills sideways
    And each tile takes the full row

  Scenario: The bound roles draw their charts under one shared window control
    Given a grow with live temperature and humidity sensors
    When the grower opens the grow page
    Then the RH band footnote rides under the strip
    And the bound roles draw their charts, with no placeholder for the unbound
    And the section owns the only history window control
    When the grower switches the history window to a day
    Then the control shows the day as active
    And the temperature chart keeps drawing

  Scenario: A failing history fetch keeps the bound card, and a retry recovers it
    Given a grow with bound temperature and humidity sensors
    When the grower opens the grow page
    And the temperature history stops answering
    And the grower switches the history window to a day
    Then the temperature card stays and names the failure
    And the temperature chart keeps drawing
    When the history answers again
    And the grower switches the history window back to a week
    Then the failure banner clears
    And the temperature chart keeps drawing

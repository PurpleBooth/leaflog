Feature: Live environment
  The overview renders no Live sensors section at all — no heading,
  no "Loading…" status line. The five environment tiles are the
  single live surface: one stream subscription updates them as the
  house pushes state, with browser-native reconnect and quiet
  degradation — last values or "—", never an alarm banner. The old
  5-second poll is gone: one open connection per page.

  Background:
    Given a grow

  @timeout:75000
  Scenario: The five env tiles update live over one connection
    Given every environment sensor is bound
    When the grower opens the grow's overview
    Then the Live sensors section is gone entirely
    And all five tiles show real readings
    And every tile's value moves off its first reading
    And one connection served them all

  Scenario: Tile colours follow a live push across the threshold
    Given the temperature and humidity sensors are bound
    When the house streams a crafted reading instead of its drift
    And the grower opens the grow's overview
    Then an in-band reading paints the temperature tile for success
    When the stream pushes a reading past the ceiling
    Then the temperature tile warns
    When the stream pushes a saturated room with the temperature back in band
    Then only the humidity tile warns

  Scenario: A dead stream degrades quietly, without an alarm banner
    Given the temperature and humidity sensors are bound and reporting
    When the grower opens the grow's overview
    Then the strip reads the live snapshot
    When the live stream dies
    Then the tiles keep showing their values
    And no alarm banner appears

  Scenario: A dead binding marks its tile and points at the grow edit page
    Given temperature is bound to a ghost entity
    When the grower opens the grow's overview
    Then the dead tile reads "—"
    And only the dead tile carries a warning mark
    And the mark names the missing data and the fix-it place
    And following the mark lands on the grow edit page

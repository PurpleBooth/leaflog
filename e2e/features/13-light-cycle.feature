Feature: Light cycle
  The light cycle editor sets the per-grow lights-on time and the
  hours on per phase, offering the cited preset defaults as
  placeholders (12 h flower for a photoperiod grow against an
  autoflower's long days) and a clear error for out-of-range hours.
  A bound light adds a caption reporting the pattern learned from
  its history — display only, the fields stay editable defaults.

  Scenario: A tuned cycle saves, persists and resets
    Given a photoperiod grow
    When the grower opens the light cycle editor
    Then the placeholders carry the cited defaults
    And nothing is overridden yet, so no reset is offered
    When the grower applies a custom cycle
    Then the editor confirms the save
    And the store holds the tuned cycle
    When the grower opens the light cycle editor again
    Then the tuned cycle survived the reload, with a reset offered
    When the grower resets the cycle
    Then the editor confirms the reset
    And the fields fall back to the defaults
    And the store holds no override

  Scenario: Undo restores the cycle the reset cleared
    Given a photoperiod grow
    When the grower opens the light cycle editor
    And the grower applies a custom cycle
    And the editor confirms the save
    When the grower resets the cycle
    Then the reset raises the undo banner
    And the fields fall back to the defaults
    When the grower undoes the reset
    Then the editor confirms the save
    And the fields show the cycle again
    And the store holds the tuned cycle

  Scenario: An autoflower grow defaults to long days through flower
    Given an autoflower grow
    When the grower opens the light cycle editor
    Then the flower phase defaults to long days too

  Scenario: A bound light captions the editor with its learned reality
    Given a grow with a bound light
    When the grower opens the light cycle editor
    Then the caption reports the learned pattern
    And the learned reality never writes into the fields

  Scenario: Binding a light captions the editor without a reload
    Given a photoperiod grow
    When the grower opens the light cycle editor
    Then no caption names a learned reality
    When the grower binds the grow's light
    Then the caption reports the learned pattern
    And the save never reloads the page
    When the grower unbinds the light
    Then no caption names a learned reality
    And the save never reloads the page

  Scenario: Out-of-range hours are rejected with a clear error
    Given a photoperiod grow
    When the grower opens the light cycle editor
    And the grower applies an impossible flowering day
    Then the editor explains the range
    And the save never reloads the page
    And nothing was stored for the cycle

  Scenario: Every phase field previews its planned day
    Given a photoperiod grow
    When the grower opens the light cycle editor
    Then each phase field previews its planned day
    And a 24-hour flowering day leaves nothing to darken
    And the vegetative preview keeps its nights

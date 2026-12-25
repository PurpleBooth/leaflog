Feature: Theme matching
  The app wears the parent Home Assistant frontend's theme:
  adoption inside the harness iframe, live re-adoption when the
  parent theme flips without a reload, and a silent built-in
  fallback when there is no readable parent.

  Scenario: The app adopts the harness theme inside the iframe
    When the app runs inside the theme harness
    Then it wears the parent's light palette
    And it follows the parent's colour scheme

  Scenario: The app re-adopts live when the parent theme flips
    When the app runs inside the theme harness
    And the parent flips to its dark theme
    Then it wears the parent's dark palette

  Scenario: The app falls back to its built-in theme without a parent
    When the app loads on its own, without a parent theme
    Then it wears the built-in light palette
    And adoption leaves no inline override behind

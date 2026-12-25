Feature: The not-measured card
  A grow with some sensor roles unbound gets one quiet card at the
  end of the Environment section, chipping every unbound charted
  role. Each chip leads into the entity bindings flow on the grow's
  edit page. A fully bound grow shows no such card, and the unbound
  roles render no chart cards.

  Scenario: A partially bound grow chips its unbound charted roles
    Given a grow with only a temperature sensor bound
    When the grower opens the grow page
    Then the not-measured card lists exactly the unbound charted roles
    And the unbound roles draw no chart cards
    And every chip leads to the bindings flow on the edit page
    When the grower follows the humidity chip
    Then the bindings flow opens without a reload

  Scenario: A fully bound grow shows no not-measured card
    Given a grow with every sensor bound
    When the grower opens the grow page
    Then no not-measured card appears

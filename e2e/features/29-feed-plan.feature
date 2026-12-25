Feature: The feed plan fits its page
  The feeding section owns the widest things on the grow page — the
  fitted plan table and the this-week dose list. The page never pans
  sideways for them: the table scrolls inside its card with the
  product column pinned, and every dose stays on one line beside its
  product.

  Background:
    Given a grow on a fitted feed schedule

  Scenario: The plan table scrolls inside its card on a phone
    When the grower opens the grow page at phone width
    Then the page never pans sideways
    And the plan table scrolls within its card
    And the product column stays pinned at the card's left edge

  Scenario: The this-week list keeps dose and name inside one cell
    When the grower opens the grow page at desktop width
    Then every dose sits on one line beside its product

  Scenario: The week columns keep their gap at tablet width
    When the grower opens the grow page at tablet width
    Then the week columns keep the prototype's gap
    And the page never pans sideways

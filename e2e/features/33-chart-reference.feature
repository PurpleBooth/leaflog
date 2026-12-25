Feature: The reference reading beside the tent
  A role's optional second binding outside the tent draws a second
  main line with its raw line under it, named in the tooltip, over
  the Day/Night strip — and leaves nothing behind once unbound.

  Scenario: A bound reference draws its lines until it is unbound
    Given a grow bound inside and outside the tent
    And the tent refuses to be its own reference
    And the day window carries both lines and a night
    When the grower looks at the Root zone charts in the day window
    Then the tent and the reference each draw a mean over a raw line
    And the tooltip names the reference beside the tent's readings
    And the Day/Night strip wears its words on every chart
    When the grower unbinds the reference
    Then the next load draws only the tent's line

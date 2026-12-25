Feature: The feeding order
  Products keep their schedule order everywhere: the editor numbers
  the rows and saves a moved order, the this-week card numbers the
  mix by it, and a logged feed writes the numbered recipe into the
  timeline.

  Scenario: Moving products in the editor saves their order
    Given a feed schedule with CalMag and Bio Bloom
    When the grower opens the schedule editor
    Then the products sit numbered with CalMag leading
    And neither end row can move past its edge
    When the grower moves Bio Bloom to the top
    Then Bio Bloom leads and CalMag cannot fall further
    When the grower moves Bio Bloom back down
    Then CalMag leads again
    When the grower moves Bio Bloom back to the top
    And saves the schedule
    Then the saved schedule keeps Bio Bloom leading

  Scenario: The this-week card numbers the mix and the log keeps the recipe
    Given a grow on the numbered schedule
    When the grower visits the grow's page
    Then the week card numbers the mix in order
    When the grower chooses Log this feed
    Then the form arrives carrying the numbered recipe
    When the grower logs 4 ml of it
    Then the timeline entry writes the recipe in full

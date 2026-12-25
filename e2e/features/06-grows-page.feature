Feature: Grow page resilience
  A grow page gathers several requests. When one of them fails, the
  page keeps rendering from whichever requests answer and the
  failure lands in the shared error banner — never a blank page,
  and the empty state cannot fake "no data" for the whole grow.

  Scenario: A failed request keeps the grow page alive
    Given a plant on a grow
    When the grower opens the grow's page while one request fails
    Then the grow page still renders the grow and the plant
    And the failure shows in the error banner
    When the failure is lifted and the grower reloads
    Then no error banner remains
    And the grow page shows again

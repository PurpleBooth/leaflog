@onboarding
Feature: First-run setup
  A fresh install greets the grower with a setup wizard. Every step
  is optional: skipping through leaves nothing created, and finishing
  lands the grower straight on their new grow's dashboard.

  Scenario: Skipping through the wizard leaves the app empty
    Given a fresh install with nothing set up
    When the grower skips through every step of the wizard
    Then no grow exists yet
    And the wizard leaves nothing behind but its dismissal

  Scenario: The wizard sets up sensors, a grow and plants in one pass
    Given the setup wizard has not been dismissed
    When the grower binds the temperature sensor in the wizard
    And starting a grow with two plants and a strain label from the wizard
    And the temperature binding stuck
    And the strain label shows on the dashboard
    And everything survives a reload
    And the wizard is gone for good

Feature: Charts under an adopted theme
  An adopted Home Assistant theme must not blank the charts. The
  adoption reaches the app as plain sRGB colours, the temperature
  line strokes exactly the adopted colour, the target band rides the
  same accent, and the tooltip speaks plainly without synthetic
  series names.

  Scenario: An adopted hex theme strokes the chart lines
    Given a grow with bound air sensors and captured readings
    When the grower opens the app under an adopted hex theme
    Then the adoption reaches the app as plain sRGB colours
    And the temperature line strokes exactly the adopted colour
    And the target band rides the same accent
    When the grower hovers the temperature chart
    Then every air card's tooltip speaks plainly

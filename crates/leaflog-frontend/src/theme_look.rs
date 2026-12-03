//! The theme look (D181): every colour the charts draw with, read
//! from the root element's theme variables with the light `leaflog`
//! literals from `tailwind.css` as the fallbacks — one table for both.
//! zrender parses only hex and `rgb()/rgba()/hsl()/hsla()` strings and
//! silently drops anything else (D135), so a variable in a wider-gamut
//! notation falls back to its literal instead of blanking a line.

use leaflog_core::Phase;

/// One palette slot: the theme variable it follows and the `leaflog`
/// literal it falls back to.
struct Slot {
    variable: &'static str,
    fallback: &'static str,
}

const PRIMARY: Slot = Slot {
    variable: "--color-primary",
    fallback: "#2e7d4f",
};
const SECONDARY: Slot = Slot {
    variable: "--color-secondary",
    fallback: "#4c5f4e",
};
const INK: Slot = Slot {
    variable: "--color-base-content",
    fallback: "#1d2b1f",
};
const STRIP: Slot = Slot {
    variable: "--color-base-300",
    fallback: "#dbe5da",
};

/// The chart's colours for the active theme.
#[derive(Debug, Clone)]
pub struct ChartLook {
    /// The main series line, the band fill, and the pair input dots
    /// (`--color-primary`).
    pub primary: String,
    /// The pair runoff dots' second colour (`--color-secondary`), kept
    /// distinct from the input series so the two are tellable apart.
    pub secondary: String,
    /// Axis labels and the axis name (`--color-base-content`).
    pub ink: String,
    /// Axis lines, ticks, and gridlines: the ink at half opacity —
    /// subtle, not competing with the data.
    pub muted: String,
    /// The Day/Night strip's Night blocks (`--color-base-300`): the
    /// theme's hairline tone, chrome without a hue of its own.
    pub strip: String,
}

impl ChartLook {
    /// The light `leaflog` palette: every slot's fallback, and the look
    /// outside a browser context.
    #[must_use]
    pub fn fallback() -> Self {
        Self {
            primary: PRIMARY.fallback.to_owned(),
            secondary: SECONDARY.fallback.to_owned(),
            ink: INK.fallback.to_owned(),
            muted: fade(INK.fallback),
            strip: STRIP.fallback.to_owned(),
        }
    }

    /// Reads every slot off the root element's computed style, where
    /// the daisyUI theme and an adopted parent theme both land; a
    /// missing or unparseable variable keeps its literal.
    #[must_use]
    pub fn resolve() -> Self {
        let mut look = Self::fallback();
        let Some(style) = root_style() else {
            return look;
        };
        look.primary = slot_value(&style, &PRIMARY);
        look.secondary = slot_value(&style, &SECONDARY);
        look.ink = slot_value(&style, &INK);
        look.muted = fade(&look.ink);
        look.strip = slot_value(&style, &STRIP);
        look
    }
}

/// The Gantt's phase colours: one bar colour per phase, the calm
/// botanical palette in both themes.
#[must_use]
pub const fn phase_color(phase: Phase) -> &'static str {
    match phase {
        Phase::Germination => "#8bc34a",
        Phase::Seedling => "#66bb6a",
        Phase::Vegetative => "#4caf50",
        Phase::Flower => "#ab47bc",
        Phase::Drying => "#ff9800",
        Phase::Curing => "#a1887f",
    }
}

/// The colour grammar the chart renderer's own parser accepts: hex
/// forms and the functional `rgb()/rgba()/hsl()/hsla()` notations
/// (zrender has no `oklch()`/`color-mix()`/`lab()` support and
/// silently skips unparseable strokes and fills). Anything else is
/// rejected so an exotic adopted-theme format can never blank the
/// charts — the literal takes over (D135).
#[must_use]
pub fn chart_safe_color(colour: &str) -> bool {
    let body = colour.trim().to_ascii_lowercase();
    if let Some(hex) = body.strip_prefix('#') {
        return matches!(hex.len(), 3 | 4 | 6 | 8) && hex.chars().all(|c| c.is_ascii_hexdigit());
    }
    ["rgb(", "rgba(", "hsl(", "hsla("]
        .iter()
        .any(|prefix| body.starts_with(prefix))
}

/// The root element's computed style; `None` outside a browser.
fn root_style() -> Option<web_sys::CssStyleDeclaration> {
    let window = web_sys::window()?;
    let root = window.document()?.document_element()?;
    window.get_computed_style(&root).ok().flatten()
}

/// One slot's live value, or its literal when the variable is unset or
/// holds a colour the renderer cannot parse.
fn slot_value(style: &web_sys::CssStyleDeclaration, slot: &Slot) -> String {
    style
        .get_property_value(slot.variable)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| chart_safe_color(value))
        .unwrap_or_else(|| slot.fallback.to_owned())
}

/// A chart-safe colour at half opacity: hex colours gain (or replace)
/// an alpha byte; comma-separated functional colours gain (or replace)
/// a fourth `0.5` part under the `rgba`/`hsla` name the parser requires
/// for four parts.
fn fade(colour: &str) -> String {
    let colour = colour.trim();
    if let Some(hex) = colour.strip_prefix('#') {
        let rgb = match hex.len() {
            3 => hex
                .chars()
                .flat_map(|digit| [digit, digit])
                .collect::<String>(),
            4 => hex
                .chars()
                .take(3)
                .flat_map(|digit| [digit, digit])
                .collect(),
            _ => hex.get(..6).unwrap_or_default().to_owned(),
        };
        return format!("#{rgb}80");
    }
    let Some(open) = colour.find('(') else {
        return colour.to_owned();
    };
    let (name, rest) = colour.split_at(open);
    let body = rest.strip_prefix('(').unwrap_or(rest);
    let body = body.strip_suffix(')').unwrap_or(body);
    let mut parts: Vec<&str> = body.split(',').map(str::trim).collect();
    match parts.len() {
        3 => parts.push("0.5"),
        4 => parts[3] = "0.5",
        _ => return colour.to_owned(),
    }
    let name = name.to_ascii_lowercase();
    let name = match (name.as_str(), parts.len()) {
        ("rgb", 4) => "rgba",
        ("hsl", 4) => "hsla",
        _ => name.as_str(),
    };
    format!("{name}({})", parts.join(", "))
}

#[cfg(test)]
mod tests {
    use leaflog_core::Phase;

    use super::{ChartLook, INK, PRIMARY, SECONDARY, STRIP, chart_safe_color, fade, phase_color};

    #[test]
    fn chart_safe_color_accepts_exactly_the_renderers_grammar() {
        // Computed styles arrive in these two shapes.
        assert!(chart_safe_color("rgb(124, 77, 255)"));
        assert!(chart_safe_color("rgba(29, 43, 31, 0.5)"));
        assert!(chart_safe_color("#6fcf97"));
        assert!(chart_safe_color("#6fcf9780"));
        assert!(chart_safe_color("hsl(140, 56%, 62%)"));
        // The wide-gamut and functional notations the renderer cannot
        // parse (D135: oklch vars silently blanked every line).
        assert!(!chart_safe_color("oklch(0.72 0.19 149.6)"));
        assert!(!chart_safe_color("color-mix(in srgb, red, blue)"));
        assert!(!chart_safe_color("lab(52% 40 59)"));
        assert!(!chart_safe_color(""));
        assert!(!chart_safe_color("malformed"));
    }

    #[test]
    fn fade_puts_a_parser_colour_at_half_opacity() {
        assert_eq!(fade("#1d2b1f"), "#1d2b1f80");
        assert_eq!(fade("#fff"), "#ffffff80");
        assert_eq!(fade("#1d2b1f80"), "#1d2b1f80");
        assert_eq!(fade("rgb(29, 43, 31)"), "rgba(29, 43, 31, 0.5)");
        assert_eq!(fade("rgba(29, 43, 31, 0.9)"), "rgba(29, 43, 31, 0.5)");
        assert_eq!(fade("hsl(140, 56%, 62%)"), "hsla(140, 56%, 62%, 0.5)");
        assert_eq!(fade("rgb(29 43 31)"), "rgb(29 43 31)");
    }

    #[test]
    fn the_fallback_look_is_the_leaflog_palette() {
        let look = ChartLook::fallback();
        assert_eq!(look.primary, "#2e7d4f");
        assert_eq!(look.secondary, "#4c5f4e");
        assert_eq!(look.ink, "#1d2b1f");
        assert_eq!(look.muted, "#1d2b1f80");
        assert_eq!(look.strip, "#dbe5da");
    }

    #[test]
    fn every_slot_literal_is_the_light_theme_variable() {
        const STYLESHEET: &str = include_str!("../tailwind.css");
        for slot in [&PRIMARY, &SECONDARY, &INK, &STRIP] {
            let declaration = format!("{}: {};", slot.variable, slot.fallback);
            assert!(
                STYLESHEET.contains(&declaration),
                "the light theme no longer declares {declaration}"
            );
        }
        for phase in [
            Phase::Germination,
            Phase::Seedling,
            Phase::Vegetative,
            Phase::Flower,
            Phase::Drying,
            Phase::Curing,
        ] {
            assert!(chart_safe_color(phase_color(phase)));
        }
    }
}

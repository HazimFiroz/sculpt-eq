//! The colours of the measurement curves: schemes, the light theme's partners, and what makes a colour hard to read.

use super::state::State;

/// No neutrals (they belong to the result line and the target) and no reds (red is the EQ curve). The first two colours,
/// left and right, sit on opposite hues at similar brightness. Each colour is (dark theme, light theme).
pub struct Scheme {
    pub key: &'static str,
    pub name: &'static str,
    pub hint: &'static str,
    pub colours: [(&'static str, &'static str); 6],
}
const STEEL: (&str, &str) = ("#7fa6c2", "#3d6f93");
const AMBER: (&str, &str) = ("#e0a656", "#9a5f0e");
const TEAL: (&str, &str) = ("#6cc2ae", "#2b7a68");
const VIOLET: (&str, &str) = ("#a993dc", "#6750a6");
const SAGE: (&str, &str) = ("#a3c46f", "#567a24");
const SKY: (&str, &str) = ("#8fc7e8", "#2f6f99");
const SAND: (&str, &str) = ("#d8c66a", "#7d6e12");
const LEAF: (&str, &str) = ("#8cc66b", "#3f7a24");
const BLUE: (&str, &str) = ("#6f9be6", "#2c58a8");
pub const SCHEMES: [Scheme; 4] = [
    Scheme { key: "steel", name: "Steel and amber", hint: "Default: cool blue left, warm amber right", colours: [STEEL, AMBER, TEAL, VIOLET, SAGE, SKY] },
    Scheme { key: "teal", name: "Teal and violet", hint: "Green-blue left, violet right", colours: [TEAL, VIOLET, AMBER, STEEL, SAGE, SAND] },
    Scheme { key: "green", name: "Green and blue", hint: "Leaf green left, blue right", colours: [LEAF, BLUE, AMBER, VIOLET, TEAL, SAND] },
    Scheme {
        key: "safe", name: "Colour-blind safe", hint: "Okabe-Ito colours, told apart with any colour vision",
        colours: [("#56b4e9", "#1f6fa3"), ("#e69f00", "#9a6500"), ("#3fbf96", "#007a5e"), ("#cc79a7", "#94456f"), ("#f0e442", "#7a7000"), ("#4a8fd4", "#0b5aa2")],
    },
];

fn light_partner(colour: &str) -> Option<&'static str> {
    SCHEMES.iter().flat_map(|s| s.colours).find(|(d, _)| *d == colour).map(|(_, l)| l)
}
pub fn in_a_scheme(colour: &str) -> bool {
    light_partner(colour).is_some()
}
fn rgb(hex: &str) -> [f64; 3] {
    [1, 3, 5].map(|i| hex.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).map_or(0.0, f64::from))
}
fn max(c: [f64; 3]) -> f64 {
    c[0].max(c[1]).max(c[2])
}
fn min(c: [f64; 3]) -> f64 {
    c[0].min(c[1]).min(c[2])
}
/// A curve's colour as drawn: on the light theme schemes have their own partners, and greys are inverted.
pub fn shown(colour: &str, light: bool) -> String {
    let c = rgb(colour);
    match light_partner(colour) {
        _ if !light => colour.into(),
        Some(l) => l.into(),
        None if max(c) - min(c) > 24.0 => colour.into(),
        None => format!("rgb({},{},{})", 255.0 - c[0], 255.0 - c[1], 255.0 - c[2]),
    }
}

fn hue(c: [f64; 3]) -> f64 {
    let (top, d) = (max(c), max(c) - min(c));
    let sixth = match c {
        _ if d == 0.0 => 0.0,
        [r, g, b] if top == r => ((g - b) / d) % 6.0,
        [r, g, b] if top == g => (b - r) / d + 2.0,
        [r, g, _] => (r - g) / d + 4.0,
    };
    (sixth * 60.0 + 360.0) % 360.0
}
/// Why a colour would be hard to read on the graph, if it would. `accent` is the EQ curve's colour.
pub fn clash(colour: &str, accent: &str, light: bool) -> Option<&'static str> {
    let (c, a) = (rgb(colour).map(|v| v / 255.0), rgb(accent).map(|v| v / 255.0));
    let (d, l) = (max(c) - min(c), (max(c) + min(c)) / 2.0);
    let saturation = if d == 0.0 { 0.0 } else { d / (1.0 - (2.0 * l - 1.0).abs()) };
    let apart = (hue(c) - hue(a)).abs();
    match () {
        _ if saturation < 0.18 => Some("This is close to grey or white, like the result line and the target."),
        _ if apart.min(360.0 - apart) < 22.0 && saturation > 0.35 => Some("This is close to the EQ curve's colour."),
        _ if light && l > 0.75 => Some("This will be hard to see on the light background."),
        _ if !light && l < 0.3 => Some("This will be hard to see on the dark background."),
        _ => None,
    }
}

impl State {
    fn scheme(&self) -> &'static Scheme {
        SCHEMES.iter().find(|s| Some(s.key) == self.colour_scheme.as_deref()).unwrap_or(&SCHEMES[0])
    }
    pub fn uses_scheme(&self, key: &str) -> bool {
        self.scheme().key == key && !self.meas.iter().any(|m| m.custom_color)
    }
    /// The colour for the next measurement.
    pub fn next_colour(&self) -> &'static str {
        self.scheme().colours[self.meas.len() % 6].0
    }
    /// What gets a colour of its own: each headphone, or each curve while there is only one headphone.
    pub fn colour_groups(&self) -> Vec<(String, Vec<usize>)> {
        if self.headphones(true).len() > 1 {
            self.headphones(false).into_iter().map(|g| (self.meas[g[0]].base_name().into(), g)).collect()
        } else {
            self.meas.iter().enumerate().map(|(i, m)| (m.name.clone(), vec![i])).collect()
        }
    }
    pub fn apply_scheme(&mut self, key: &str) {
        self.colour_scheme = Some(key.into());
        let colours = self.scheme().colours;
        for (n, (_, members)) in self.colour_groups().into_iter().enumerate() {
            for i in members {
                self.meas[i].color = colours[n % 6].0.into();
                self.meas[i].custom_color = false;
            }
        }
    }
    pub fn set_custom_colour(&mut self, members: &[usize], colour: &str) {
        for i in members {
            if let Some(m) = self.meas.get_mut(*i) {
                m.color = colour.into();
                m.custom_color = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_on_the_light_theme() {
        assert_eq!(["#7fa6c2", "#ff0000", "#f0f0f2"].map(|c| shown(c, true)), ["#3d6f93", "#ff0000", "rgb(15,15,13)"]);
        assert_eq!(shown("#7fa6c2", false), "#7fa6c2");
    }

    #[test]
    fn clashes_like_the_javascript() {
        let red = "#ff3d2e";
        let grey = Some("This is close to grey or white, like the result line and the target.");
        assert_eq!((clash("#808080", red, false), clash("#ff2200", red, false)), (grey, Some("This is close to the EQ curve's colour.")));
        assert_eq!(clash("#001a66", red, false), Some("This will be hard to see on the dark background."));
        assert_eq!(clash("#c0d8ff", red, true), Some("This will be hard to see on the light background."));
        assert!(SCHEMES.iter().flat_map(|s| s.colours).all(|(d, l)| clash(d, red, false).is_none() && clash(l, red, true).is_none()));
    }
}

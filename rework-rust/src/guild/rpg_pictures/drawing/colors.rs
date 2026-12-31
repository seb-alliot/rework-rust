//! The colours of the pictures, and how one turns into another.
use tiny_skia::{
    Color, ColorU8, GradientStop, LinearGradient, Point, PremultipliedColorU8, RadialGradient,
    Shader, SpreadMode, Transform,
};

#[derive(Clone, Copy, Debug)]
pub struct Ink {
    red: u8,
    green: u8,
    blue: u8,
    opacity: u8,
}

impl Ink {
    /// From `0xRRGGBB`.
    pub const fn of(color: u32) -> Self {
        let [_, red, green, blue] = color.to_be_bytes();
        Self {
            red,
            green,
            blue,
            opacity: u8::MAX,
        }
    }

    /// The same colour seen through, from 0 to 1.
    pub const fn faded(self, opacity: f64) -> Self {
        Self {
            opacity: (opacity * 255.0 + 0.5) as u8,
            ..self
        }
    }

    /// A colour a server chose, `#RRGGBB` or `#RGB`; `None` for anything else.
    pub fn chosen(text: &str) -> Option<Self> {
        let digits = text.trim().strip_prefix('#')?;
        if !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
            return None;
        }
        let color = u32::from_str_radix(digits, 16).ok()?;
        match digits.len() {
            6 => Some(Self::of(color)),
            // Each digit stands for two of them.
            3 => {
                let (red, green, blue) = (color >> 8, (color >> 4) & 0xf, color & 0xf);
                Some(Self::of(((red << 16) + (green << 8) + blue) * 0x11))
            }
            _ => None,
        }
    }

    /// A point covered up to `coverage` by this colour.
    pub fn covering(self, coverage: u8) -> PremultipliedColorU8 {
        let opacity = part_of(self.opacity, coverage);
        ColorU8::from_rgba(self.red, self.green, self.blue, opacity).premultiply()
    }

    /// A point that has a colour of its own, seen through as much as this one.
    pub fn over(self, [red, green, blue, opacity]: [u8; 4]) -> PremultipliedColorU8 {
        let opacity = part_of(self.opacity, opacity);
        ColorU8::from_rgba(red, green, blue, opacity).premultiply()
    }
}

/// `one` out of 255 of `other`.
fn part_of(one: u8, other: u8) -> u8 {
    let product = u16::from(one) * u16::from(other);
    ((product + 127) / 255) as u8
}

impl From<Ink> for Color {
    fn from(ink: Ink) -> Self {
        Self::from_rgba8(ink.red, ink.green, ink.blue, ink.opacity)
    }
}

impl From<Ink> for Shader<'_> {
    fn from(ink: Ink) -> Self {
        Self::SolidColor(ink.into())
    }
}

fn stops(inks: &[(f32, Ink)]) -> Vec<GradientStop> {
    let stops = inks.iter();
    stops
        .map(|(place, ink)| GradientStop::new(*place, (*ink).into()))
        .collect()
}

/// `inks` one after the other between two points, each at its place from 0 to 1.
pub fn straight_shade(from: (f64, f64), to: (f64, f64), inks: &[(f32, Ink)]) -> Shader<'static> {
    let from = Point::from_xy(from.0 as f32, from.1 as f32);
    let to = Point::from_xy(to.0 as f32, to.1 as f32);
    let (pad, usual) = (SpreadMode::Pad, Transform::identity());
    LinearGradient::new(from, to, stops(inks), pad, usual)
        .unwrap_or(Shader::SolidColor(Color::TRANSPARENT))
}

/// `inks` one around the other, between two circles of the same centre.
pub fn round_shade(
    center: (f64, f64),
    inner: f64,
    outer: f64,
    inks: &[(f32, Ink)],
) -> Shader<'static> {
    let center = Point::from_xy(center.0 as f32, center.1 as f32);
    let (inner, outer) = (inner as f32, outer as f32);
    let (pad, usual) = (SpreadMode::Pad, Transform::identity());
    RadialGradient::new(center, inner, center, outer, stops(inks), pad, usual)
        .unwrap_or(Shader::SolidColor(Color::TRANSPARENT))
}

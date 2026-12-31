//! The words of the pictures, in the font the bot wrote them with. The emojis that font
//! doesn't have come from the others of the machine, else as an empty square.
use std::{
    path::PathBuf,
    sync::{LazyLock, Mutex, PoisonError},
};

use cosmic_text::{
    Attrs, Buffer, Family, FontSystem, LayoutGlyph, Metrics, Shaping, SwashCache, SwashContent,
    SwashImage, Wrap,
    fontdb::{Database, FaceInfo, ID, Query, Source, Weight},
};
use runique::prelude::tracing;
use tiny_skia::{Pixmap, PixmapPaint, Transform};

use super::{Canvas, Ink};

/// Where Alpine, Debian, Arch and Windows keep the font, the first one found being used.
const PLACES: [&str; 6] = [
    "/usr/share/fonts/ttf-dejavu/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/dejavu/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
    "C:\\Windows\\Fonts\\arialbd.ttf",
    "C:\\Windows\\Fonts\\segoeuib.ttf",
];

struct Fonts {
    system: FontSystem,
    painter: SwashCache,
    face: FaceInfo,
    /// How far under its middle a line is written, for a size of 1.
    middle: f32,
}

/// Read once: looking through the fonts of a machine takes a while.
static FONTS: LazyLock<Option<Mutex<Fonts>>> = LazyLock::new(|| {
    let fonts = Fonts::found();
    if fonts.is_none() {
        tracing::warn!("aucune police sur cette machine : les images du jeu ne sont pas dessinées");
    }
    fonts.map(Mutex::new)
});

/// The usual font among those installed, else any of them.
fn installed(fonts: &Database) -> Option<ID> {
    let usual = Query {
        families: &[
            Family::Name("DejaVu Sans"),
            Family::Name("Arial"),
            Family::SansSerif,
        ],
        weight: Weight::BOLD,
        ..Query::default()
    };
    let any = || fonts.faces().next().map(|face| face.id);
    fonts.query(&usual).or_else(any)
}

impl Fonts {
    fn found() -> Option<Self> {
        let mut system = FontSystem::new();
        let mut places = PLACES.iter().map(PathBuf::from);
        let place = places.find(|place| place.is_file());
        let read = place.and_then(|place| {
            let faces = system.db_mut().load_font_source(Source::File(place));
            faces.first().copied()
        });
        let id = read.or_else(|| installed(system.db()))?;
        let face = system.db().face(id)?.clone();
        let font = system.get_font(id, face.weight)?;
        let metrics = font.metrics();
        // What goes under the line is counted below zero.
        let middle = (metrics.ascent + metrics.descent) / 2.0 / f32::from(metrics.units_per_em);
        Some(Self {
            system,
            painter: SwashCache::new(),
            face,
            middle,
        })
    }

    /// `text` on one line, and how wide it is.
    fn laid(&mut self, text: &str, size: f64) -> (Vec<LayoutGlyph>, f32) {
        let text = text.replace(char::is_control, " ");
        let family = self.face.families.first();
        let family = family.map_or(Family::SansSerif, |(name, _)| Family::Name(name));
        let font = Attrs::new()
            .family(family)
            .weight(self.face.weight)
            .stretch(self.face.stretch)
            .style(self.face.style);
        let size = size as f32;
        let mut line = Buffer::new_empty(Metrics::new(size, size));
        line.set_wrap(Wrap::None);
        line.set_text(&text, &font, Shaping::Advanced, None);
        line.shape_until_scroll(&mut self.system, false);
        let run = line.layout_runs().next();
        run.map_or_else(Default::default, |run| (run.glyphs.to_vec(), run.line_w))
    }
}

/// Runs `work` with the fonts, `None` when there is none.
fn with_fonts<T>(work: impl FnOnce(&mut Fonts) -> T) -> Option<T> {
    let fonts = FONTS.as_ref()?;
    // A drawing that failed leaves the fonts as they were.
    let mut fonts = fonts.lock().unwrap_or_else(PoisonError::into_inner);
    Some(work(&mut fonts))
}

pub(super) fn can_write() -> bool {
    FONTS.is_some()
}

pub fn width_of(text: &str, size: f64) -> f64 {
    let width = with_fonts(|fonts| fonts.laid(text, size).1);
    f64::from(width.unwrap_or_default())
}

/// `text` cut until it is `widest` at the most, with an ellipsis at its end.
pub fn shortened(text: &str, size: f64, widest: f64) -> String {
    let mut text = text.to_string();
    while width_of(&text, size) > widest && text.chars().count() > 4 {
        // The second time, the last one is the ellipsis of the first.
        text.pop();
        text.pop();
        text.push('…');
    }
    text
}

/// Which side of a text its place is.
#[derive(Clone, Copy)]
pub enum Side {
    Left,
    Center,
    Right,
}

impl Canvas {
    /// Writes `text`, its middle at the height of `y`.
    pub fn write(&mut self, text: &str, (x, y): (f64, f64), size: f64, ink: Ink, side: Side) {
        let lower = with_fonts(|fonts| fonts.middle).unwrap_or_default();
        let line = y + f64::from(lower) * size;
        self.write_above(text, (x, line), size, ink, side);
    }

    /// Writes `text` on a line at the height of `y`.
    pub fn write_above(&mut self, text: &str, (x, y): (f64, f64), size: f64, ink: Ink, side: Side) {
        with_fonts(|fonts| {
            let (glyphs, width) = fonts.laid(text, size);
            let left = match side {
                Side::Left => x as f32,
                Side::Center => x as f32 - width / 2.0,
                Side::Right => x as f32 - width,
            };
            // Letters are only sharp on a whole line of points.
            let line = y.round() as f32;
            for glyph in glyphs {
                let glyph = glyph.physical((left, line), 1.0);
                let Fonts {
                    system, painter, ..
                } = &mut *fonts;
                if let Some(image) = painter.get_image_uncached(system, glyph.cache_key) {
                    self.stamp(&image, (glyph.x, glyph.y), ink);
                }
            }
        });
    }

    /// Lays a letter whose line starts at this place.
    fn stamp(&mut self, letter: &SwashImage, (x, y): (i32, i32), ink: Ink) {
        let place = &letter.placement;
        // A space has no points.
        let Some(mut points) = Pixmap::new(place.width, place.height) else {
            return;
        };
        let pixels = points.pixels_mut().iter_mut();
        match letter.content {
            SwashContent::Mask => {
                for (point, coverage) in pixels.zip(&letter.data) {
                    *point = ink.covering(*coverage);
                }
            }
            SwashContent::Color | SwashContent::SubpixelMask => {
                for (point, color) in pixels.zip(letter.data.as_chunks::<4>().0) {
                    *point = ink.over(*color);
                }
            }
        }
        let seen = PixmapPaint {
            opacity: self.opacity as f32,
            ..PixmapPaint::default()
        };
        let (left, top) = (x + place.left, y - place.top);
        let usual = Transform::identity();
        self.pixels
            .draw_pixmap(left, top, points.as_ref(), &seen, usual, None);
    }
}

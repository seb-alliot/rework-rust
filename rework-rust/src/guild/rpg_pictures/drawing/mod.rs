//! What the pictures are drawn with: a canvas that draws as the one of a browser does,
//! which the bot used.
mod colors;
mod halo;
mod letters;
mod outline;

use runique::prelude::tracing;
use tiny_skia::{
    FillRule, LineCap, LineJoin, Mask, Paint, Path, Pixmap, Rect, Shader, Stroke, StrokeDash,
    Transform,
};

pub use colors::{Ink, round_shade, straight_shade};
pub use halo::Halo;
pub use letters::{Side, shortened, width_of};
pub use outline::Outline;

/// A line of this width, its corners pointed as a browser leaves them.
pub fn pen(width: f64) -> Stroke {
    Stroke {
        width: width as f32,
        miter_limit: 10.0,
        ..Stroke::default()
    }
}

/// The same, its ends round.
pub fn soft_pen(width: f64) -> Stroke {
    Stroke {
        line_cap: LineCap::Round,
        ..pen(width)
    }
}

/// The same, its ends and its corners round.
pub fn round_pen(width: f64) -> Stroke {
    Stroke {
        line_join: LineJoin::Round,
        ..soft_pen(width)
    }
}

/// A line cut in dashes of `drawn`, `skipped` apart.
pub fn dashed_pen(width: f64, drawn: f32, skipped: f32) -> Stroke {
    Stroke {
        dash: StrokeDash::new(vec![drawn, skipped], 0.0),
        ..pen(width)
    }
}

pub struct Canvas {
    pixels: Pixmap,
    /// How much of what is drawn next is seen, from 0 to 1.
    pub opacity: f64,
    /// What shines around what is drawn next.
    pub halo: Option<Halo>,
}

impl Canvas {
    /// `None` when there is no font to write with: a picture without words says nothing.
    pub fn new(width: f64, height: f64) -> Option<Self> {
        if !letters::can_write() {
            return None;
        }
        let pixels = Pixmap::new(width as u32, height as u32)?;
        Some(Self {
            pixels,
            opacity: 1.0,
            halo: None,
        })
    }

    fn paint<'a>(&self, shade: impl Into<Shader<'a>>) -> Paint<'a> {
        let mut shader = shade.into();
        shader.apply_opacity(self.opacity as f32);
        Paint {
            shader,
            ..Paint::default()
        }
    }

    fn fill_path(&mut self, path: &Path, paint: &Paint<'_>, within: Option<&Mask>) {
        let usual = Transform::identity();
        self.pixels
            .fill_path(path, paint, FillRule::Winding, usual, within);
    }

    pub fn rectangle<'a>(
        &mut self,
        (x, y): (f64, f64),
        (width, height): (f64, f64),
        shade: impl Into<Shader<'a>>,
    ) {
        let rectangle = Rect::from_xywh(x as f32, y as f32, width as f32, height as f32);
        let paint = self.paint(shade);
        if let Some(rectangle) = rectangle {
            self.pixels
                .fill_rect(rectangle, &paint, Transform::identity(), None);
        }
    }

    pub fn fill<'a>(&mut self, outline: &Outline, shade: impl Into<Shader<'a>>) {
        let paint = self.paint(shade);
        if let Some(path) = outline.path() {
            self.shine(&path, &paint);
            self.fill_path(&path, &paint, None);
        }
    }

    /// Fills the part of `outline` that is inside `around`.
    pub fn fill_within(&mut self, around: &Outline, outline: &Outline, ink: Ink) {
        let mask = Mask::new(self.pixels.width(), self.pixels.height());
        let (Some(mut mask), Some(around)) = (mask, around.path()) else {
            return;
        };
        mask.fill_path(&around, FillRule::Winding, true, Transform::identity());
        let paint = self.paint(ink);
        if let Some(path) = outline.path() {
            self.fill_path(&path, &paint, Some(&mask));
        }
    }

    pub fn stroke(&mut self, outline: &Outline, pen: &Stroke, ink: Ink) {
        let Some(path) = outline.path() else {
            return;
        };
        let paint = self.paint(ink);
        if self.halo.is_some()
            && let Some(line) = path.stroke(pen, 1.0)
        {
            self.shine(&line, &paint);
        }
        self.pixels
            .stroke_path(&path, &paint, pen, Transform::identity(), None);
    }
}

/// The picture `draw` makes, as PNG, drawn away from the requests. `None`, with a warning,
/// when it can't be: its screen stays in words.
pub async fn painted(
    name: &'static str,
    draw: impl FnOnce() -> Option<Canvas> + Send + 'static,
) -> Option<Vec<u8>> {
    let picture = base_images::apart(move || draw()?.pixels.encode_png().ok()).await;
    if picture.is_none() {
        tracing::warn!(name, "image du jeu non dessinée : l'écran part en texte");
    }
    picture
}

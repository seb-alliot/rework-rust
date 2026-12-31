//! The picture of a captcha: the code in letters turned and moved, among lines and dots,
//! beside the icon of the server when it wants it.
// Bot: captchaService.ts, `renderCaptchaImage`.
mod brand;
mod canvas;

use std::{f32::consts::TAU, io::Cursor};

use image::ImageFormat;
use runique::prelude::*;

use self::{
    brand::{Brand, ICON},
    canvas::{Canvas, Color, Point},
};
use super::{Captcha, chance::below};
use discord_shared::checks::failures::Failed;

const CODE_WIDTH: u32 = 360;
const HEIGHT: u32 = 140;
/// The band on the left, with the icon.
const BAND_WIDTH: u32 = 120;
const BACKGROUND: [u8; 3] = [43, 45, 49];
/// Straight pieces a curved line is made of.
const PIECES: u8 = 32;

/// The outlines of each symbol in DejaVu Sans Bold, the font of the TypeScript bot, by
/// thousandths of its size and around its middle.
static LETTERS: LazyLock<HashMap<char, Vec<Vec<Point>>>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("letters.json")).expect("the letters are well written")
});

/// In PNG.
pub async fn of_code(captcha: &Captcha<'_>, code: &str) -> Result<Vec<u8>, Failed> {
    let brand = if captcha.settings.captcha_use_server_icon {
        brand::of_server(captcha.guild_id()).await
    } else {
        Arc::new(None)
    };
    let code = code.to_string();
    let drawing = tokio::task::spawn_blocking(move || draw(&code, (*brand).as_ref()));
    drawing.await.unwrap_or_else(|error| {
        tracing::error!(%error, "dessin du captcha interrompu");
        Err(Failed::Undelivered("dessin du captcha interrompu"))
    })
}

fn draw(code: &str, brand: Option<&Brand>) -> Result<Vec<u8>, Failed> {
    let start = if brand.is_some() { BAND_WIDTH } else { 0 };
    let width = CODE_WIDTH + start;
    let mut canvas = Canvas::new(width, HEIGHT, BACKGROUND);
    if let Some(brand) = brand {
        draw_band(&mut canvas, brand);
    }
    let left = start as f32;
    for _ in 0..8 {
        let color = color_from(100)?;
        let line_width = 1.0 + between(0, 2)?;
        let mut ends = [(0.0, 0.0); 4];
        for end in &mut ends {
            *end = (left + between(0, width as i32)?, between(0, HEIGHT as i32)?);
        }
        canvas.stroke(&curve(ends), line_width, color, 0.35);
    }
    let step = CODE_WIDTH as f32 / (code.chars().count() + 1) as f32;
    for (place, symbol) in code.chars().enumerate() {
        let size = between(52, 68)?;
        let color = color_from(180)?;
        let x = left + step * (place as f32 + 0.7) + between(-8, 9)?;
        let y = HEIGHT as f32 / 2.0 + between(-12, 13)?;
        let turned = between(-25, 26)?.to_radians();
        let letter = LETTERS.get(&symbol).map(Vec::as_slice).unwrap_or_default();
        canvas.fill(&placed(letter, size, (x, y), turned), color);
    }
    for _ in 0..120 {
        let color = color_from(0)?;
        let (x, y) = (start + below(CODE_WIDTH)?, below(HEIGHT)?);
        for (across, down) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            canvas.lay(x + across, y + down, color, 0.4);
        }
    }
    let mut written = Cursor::new(Vec::new());
    let done = canvas.0.write_to(&mut written, ImageFormat::Png);
    done.map_err(|error| {
        tracing::error!(%error, "image du captcha non écrite");
        Failed::Undelivered("image du captcha non écrite")
    })?;
    Ok(written.into_inner())
}

/// From `least`, under `limit`.
fn between(least: i32, limit: i32) -> Result<f32, Failed> {
    let drawn = below(least.abs_diff(limit))?;
    Ok(least as f32 + drawn as f32)
}

/// No part of it darker than `least`.
fn color_from(least: i32) -> Result<Color, Failed> {
    Ok([
        between(least, 255)?,
        between(least, 255)?,
        between(least, 255)?,
    ])
}

/// The color of the server fading into the background, then its icon in a ring.
fn draw_band(canvas: &mut Canvas, brand: &Brand) {
    let color = brand.color.map(f32::from);
    let background = BACKGROUND.map(f32::from);
    for x in 0..BAND_WIDTH {
        let faded = (x as f32 + 0.5) / BAND_WIDTH as f32;
        let mut shade = color;
        for (part, under) in shade.iter_mut().zip(background) {
            *part += (under - *part) * faded;
        }
        for y in 0..HEIGHT {
            canvas.lay(x, y, shade, 0.55 + 0.45 * faded);
        }
    }

    let radius = ICON as f32 / 2.0;
    let (left, top) = ((BAND_WIDTH - ICON) / 2, (HEIGHT - ICON) / 2);
    for (x, y, pixel) in brand.icon.enumerate_pixels() {
        let away = (x as f32 + 0.5 - radius).hypot(y as f32 + 0.5 - radius);
        let shown = (radius + 0.5 - away).clamp(0.0, 1.0);
        let [red, green, blue, opacity] = pixel.0.map(f32::from);
        let opacity = shown * opacity / 255.0;
        canvas.lay(left + x, top + y, [red, green, blue], opacity);
    }
    let middle = (BAND_WIDTH as f32 / 2.0, HEIGHT as f32 / 2.0);
    let ring: Vec<Point> = (0..=64_u8)
        .map(|part| {
            let (down, across) = (TAU * f32::from(part) / 64.0).sin_cos();
            let far = radius + 2.0;
            (middle.0 + across * far, middle.1 + down * far)
        })
        .collect();
    canvas.stroke(&ring, 3.0, color, 0.9);
}

/// The curve from the first point to the last, drawn towards the two others.
fn curve(ends: [Point; 4]) -> Vec<Point> {
    let along = |part: u8| {
        let after = f32::from(part) / f32::from(PIECES);
        let before = 1.0 - after;
        let weights = [
            before * before * before,
            3.0 * before * before * after,
            3.0 * before * after * after,
            after * after * after,
        ];
        let weighted = ends.iter().zip(weights);
        weighted.fold((0.0, 0.0), |(x, y), (end, weight)| {
            (x + end.0 * weight, y + end.1 * weight)
        })
    };
    (0..=PIECES).map(along).collect()
}

/// The letter at its size, turned around its middle, which is put at `middle`.
fn placed(letter: &[Vec<Point>], size: f32, middle: Point, turned: f32) -> Vec<Vec<Point>> {
    let (sin, cos) = turned.sin_cos();
    let place = |(x, y): &Point| {
        let (x, y) = (x * size / 1000.0, y * size / 1000.0);
        (middle.0 + x * cos - y * sin, middle.1 + x * sin + y * cos)
    };
    let outlines = letter.iter();
    outlines
        .map(|outline| outline.iter().map(place).collect())
        .collect()
}

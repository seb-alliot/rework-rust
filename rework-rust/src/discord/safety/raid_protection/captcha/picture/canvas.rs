//! Drawing on a picture, each edge softened by how much of the pixel it covers.
use image::{Rgb, RgbImage};

pub type Color = [f32; 3];
pub type Point = (f32, f32);

/// How many lines each row of pixels is cut in to fill a shape.
const LINES: u32 = 4;

pub struct Canvas(pub RgbImage);

impl Canvas {
    pub fn new(width: u32, height: u32, background: [u8; 3]) -> Self {
        Self(RgbImage::from_pixel(width, height, Rgb(background)))
    }

    /// Lays the color over a pixel; nothing outside of the picture.
    pub fn lay(&mut self, x: u32, y: u32, color: Color, opacity: f32) {
        let Some(Rgb(pixel)) = self.0.get_pixel_mut_checked(x, y) else {
            return;
        };
        for (under, over) in pixel.iter_mut().zip(color) {
            *under = (f32::from(*under) * (1.0 - opacity) + over * opacity).round() as u8;
        }
    }

    /// A line through `points`, which doesn't show through itself where it turns.
    pub fn stroke(&mut self, points: &[Point], line_width: f32, color: Color, opacity: f32) {
        let (width, height) = self.0.dimensions();
        let mut covered = vec![0.0_f32; (width * height) as usize];
        let reach = line_width / 2.0 + 0.5;
        for ends in points.windows(2) {
            let (from, to) = (ends[0], ends[1]);
            let columns = pixels(from.0.min(to.0) - reach, from.0.max(to.0) + reach, width);
            for y in pixels(from.1.min(to.1) - reach, from.1.max(to.1) + reach, height) {
                for x in columns.clone() {
                    let away = distance((x as f32 + 0.5, y as f32 + 0.5), from, to);
                    let covered = &mut covered[(y * width + x) as usize];
                    *covered = covered.max((reach - away).clamp(0.0, 1.0));
                }
            }
        }
        for (place, covered) in (0..).zip(covered) {
            if covered > 0.0 {
                self.lay(place % width, place / width, color, covered * opacity);
            }
        }
    }

    /// Fills a shape of one or several outlines; those turning the other way are holes.
    pub fn fill(&mut self, outlines: &[Vec<Point>], color: Color) {
        let (width, height) = self.0.dimensions();
        let heights = outlines.iter().flatten().map(|point| point.1);
        let (top, bottom) = heights.fold((f32::MAX, f32::MIN), |(top, bottom), y| {
            (top.min(y), bottom.max(y))
        });
        for y in pixels(top, bottom, height) {
            let mut covered = vec![0.0_f32; width as usize];
            for line in 0..LINES {
                let line = y as f32 + (line as f32 + 0.5) / LINES as f32;
                for (from, to) in inside(outlines, line) {
                    for x in pixels(from, to, width) {
                        let part = to.min(x as f32 + 1.0) - from.max(x as f32);
                        covered[x as usize] += part.max(0.0) / LINES as f32;
                    }
                }
            }
            for (x, covered) in (0..).zip(covered) {
                if covered > 0.0 {
                    self.lay(x, y, color, covered.min(1.0));
                }
            }
        }
    }
}

/// The pixels between two places, those of the picture only.
fn pixels(from: f32, to: f32, most: u32) -> std::ops::Range<u32> {
    // A negative place becomes the first pixel.
    from.floor() as u32..(to.ceil() as u32).min(most)
}

/// From `point` to the segment between `from` and `to`.
fn distance(point: Point, from: Point, to: Point) -> f32 {
    let (along_x, along_y) = (to.0 - from.0, to.1 - from.1);
    let (x, y) = (point.0 - from.0, point.1 - from.1);
    let length = along_x * along_x + along_y * along_y;
    let part = if length > 0.0 {
        ((x * along_x + y * along_y) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (x - along_x * part).hypot(y - along_y * part)
}

/// What a horizontal line crosses of the shape, from one edge to the next.
fn inside(outlines: &[Vec<Point>], line: f32) -> Vec<Point> {
    let mut crossed: Vec<(f32, i32)> = Vec::new();
    for outline in outlines {
        let next = outline.iter().cycle().skip(1);
        for (from, to) in outline.iter().zip(next) {
            if (from.1 <= line) != (to.1 <= line) {
                let x = from.0 + (line - from.1) * (to.0 - from.0) / (to.1 - from.1);
                crossed.push((x, if from.1 < to.1 { 1 } else { -1 }));
            }
        }
    }
    crossed.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut turns = 0;
    let mut spans = Vec::new();
    for edges in crossed.windows(2) {
        turns += edges[0].1;
        if turns != 0 {
            spans.push((edges[0].0, edges[1].0));
        }
    }
    spans
}

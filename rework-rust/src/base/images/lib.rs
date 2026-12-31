//! Pictures read, then written again at the size wanted: what they carried besides their
//! colours, such as where a photo was taken, is lost. AVIF can't be read here.
use std::io::Cursor;

use image::{
    DynamicImage, ImageBuffer, ImageDecoder, ImageReader, Limits, codecs::jpeg::JpegEncoder,
    imageops::FilterType, metadata::Orientation,
};
use moxcms::{ColorProfile, DataColorSpace, Layout, TransformOptions};
use runique::{axum::body::Bytes, tokio::task::spawn_blocking};
use webp::Encoder;

mod grey;

pub use grey::Grey;

/// A picture written again.
pub struct Written {
    pub content: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// `picture` in WebP, no side over `longest_side`; `None` when it can't be read.
pub async fn as_webp(picture: Bytes, longest_side: u32, quality: u8) -> Option<Written> {
    apart(move || webp(&picture, longest_side, quality)).await
}

/// `picture` in JPEG, filling `width` by `height`: what goes past is cut on both sides.
/// `None` when it can't be read.
pub async fn as_cover(picture: Bytes, width: u32, height: u32, quality: u8) -> Option<Vec<u8>> {
    apart(move || cover(&picture, width, height, quality)).await
}

/// `picture` in JPEG, no side over `longest_side`; `None` when it can't be read.
pub async fn as_thumbnail(picture: Bytes, longest_side: u32, quality: u8) -> Option<Vec<u8>> {
    apart(move || thumbnail(&picture, longest_side, quality)).await
}

/// `picture` in shades of grey, `widest` at the most; `None` when it can't be read or when a
/// side is under `smallest_side`. It holds its thread: to be called away from the requests.
pub fn in_grey(picture: &[u8], widest: u32, smallest_side: u32) -> Option<Grey> {
    let image = read(picture)?;
    let is_big_enough = image.width().min(image.height()) >= smallest_side;
    is_big_enough.then(|| Grey::of(&image, widest))
}

/// Runs `work` away from the requests, which it would hold. A picture made to break its
/// reader only ends `work`.
pub async fn apart<T: Send + 'static>(
    work: impl FnOnce() -> Option<T> + Send + 'static,
) -> Option<T> {
    spawn_blocking(work).await.ok().flatten()
}

/// The picture, upright and in the usual colours: a phone writes how it was held, and
/// what its own colours mean. `None` when it can't be read. It holds its thread.
pub fn read(picture: &[u8]) -> Option<DynamicImage> {
    let reader = ImageReader::new(Cursor::new(picture));
    let mut decoder = reader.with_guessed_format().ok()?.into_decoder().ok()?;
    Limits::default().reserve(decoder.total_bytes()).ok()?;
    let held = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let colours = decoder.icc_profile().ok().flatten();
    let mut image = DynamicImage::from_decoder(decoder).ok()?;
    image.apply_orientation(held);
    let usual = colours.and_then(|colours| in_srgb(&image, &colours));
    Some(usual.unwrap_or(image))
}

/// `image` in sRGB, the only colours written here; `None` when `colours`, an ICC profile,
/// can't be followed or isn't about red, green and blue.
fn in_srgb(image: &DynamicImage, colours: &[u8]) -> Option<DynamicImage> {
    let colours = ColorProfile::new_from_slice(colours).ok()?;
    if colours.color_space != DataColorSpace::Rgb {
        return None;
    }
    let (width, height) = (image.width(), image.height());
    let changed = |pixels: &[u8], layout| {
        let usual = ColorProfile::new_srgb();
        let change = colours
            .create_transform_8bit(layout, &usual, layout, TransformOptions::default())
            .ok()?;
        let mut changed = vec![0; pixels.len()];
        change.transform(pixels, &mut changed).ok()?;
        Some(changed)
    };
    if image.color().has_alpha() {
        let pixels = changed(&image.to_rgba8(), Layout::Rgba)?;
        ImageBuffer::from_raw(width, height, pixels).map(DynamicImage::ImageRgba8)
    } else {
        let pixels = changed(&image.to_rgb8(), Layout::Rgb)?;
        ImageBuffer::from_raw(width, height, pixels).map(DynamicImage::ImageRgb8)
    }
}

fn webp(picture: &[u8], longest_side: u32, quality: u8) -> Option<Written> {
    let image = read(picture)?;
    let (width, height) = within(image.width(), image.height(), longest_side);
    let image = if (width, height) == (image.width(), image.height()) {
        image
    } else {
        image.resize_exact(width, height, FilterType::CatmullRom)
    };
    let quality = f32::from(quality);
    let content = if image.color().has_alpha() {
        let pixels = image.into_rgba8();
        Encoder::from_rgba(&pixels, width, height).encode_simple(false, quality)
    } else {
        let pixels = image.into_rgb8();
        Encoder::from_rgb(&pixels, width, height).encode_simple(false, quality)
    };
    Some(Written {
        content: content.ok()?.to_vec(),
        width,
        height,
    })
}

/// The size of the whole picture, no side over `longest`.
fn within(width: u32, height: u32, longest: u32) -> (u32, u32) {
    let scale = (f64::from(longest) / f64::from(width.max(height))).min(1.0);
    let scaled = |side: u32| ((f64::from(side) * scale).round() as u32).max(1);
    (scaled(width), scaled(height))
}

fn cover(picture: &[u8], width: u32, height: u32, quality: u8) -> Option<Vec<u8>> {
    let image = read(picture)?.resize_to_fill(width, height, FilterType::CatmullRom);
    jpeg(image, quality)
}

fn thumbnail(picture: &[u8], longest_side: u32, quality: u8) -> Option<Vec<u8>> {
    let image = read(picture)?;
    let (width, height) = within(image.width(), image.height(), longest_side);
    jpeg(
        image.resize_exact(width, height, FilterType::CatmullRom),
        quality,
    )
}

fn jpeg(image: DynamicImage, quality: u8) -> Option<Vec<u8>> {
    let mut content = Vec::new();
    let encoder = JpegEncoder::new_with_quality(&mut content, quality);
    on_black(image).write_with_encoder(encoder).ok()?;
    Some(content)
}

/// The picture without its transparency, which JPEG doesn't have.
fn on_black(image: DynamicImage) -> image::RgbImage {
    if !image.color().has_alpha() {
        return image.into_rgb8();
    }
    let image = image.into_rgba8();
    image::RgbImage::from_fn(image.width(), image.height(), |x, y| {
        let [red, green, blue, alpha] = image.get_pixel(x, y).0;
        let seen = |colour: u8| (u16::from(colour) * u16::from(alpha) / 255) as u8;
        image::Rgb([seen(red), seen(green), seen(blue)])
    })
}

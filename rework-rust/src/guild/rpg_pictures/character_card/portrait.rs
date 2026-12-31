//! The portrait of a character: the avatar of the player, else the first letter of their
//! name.
use std::{
    sync::{Arc, LazyLock},
    time::Duration,
};

use image::imageops::FilterType;
use runique::{axum::body::Bytes, prelude::tracing};
use tiny_skia::{ColorU8, FilterQuality, Pattern, Pixmap, SpreadMode, Transform};

use super::{SOFT_VIOLET, TEXT, VIOLET};
use crate::drawing::{Canvas, Outline, Side, pen};
use base_discord::{
    DiscordError,
    requests::{api::HTTP, recent::Recent},
};

const X: f64 = 170.0;
const Y: f64 = 160.0;
const RADIUS: f64 = 96.0;

const KEPT: Duration = Duration::from_secs(30 * 60);
/// A click is answered within three seconds: the card doesn't wait for a slow avatar.
const PATIENCE: Duration = Duration::from_millis(1_500);

/// By address: an avatar changed on Discord has another one.
static AVATARS: LazyLock<Recent<Bytes>> =
    LazyLock::new(|| Recent::new(KEPT, KEPT).keeping_at_most(300));

async fn fetched(address: &str) -> Result<Bytes, DiscordError> {
    let unavailable = |why: String| DiscordError::Unavailable(why);
    let answer = HTTP.get(address).timeout(PATIENCE).send().await;
    let answer = answer.map_err(|error| unavailable(error.to_string()))?;
    if !answer.status().is_success() {
        return Err(DiscordError::Refused(answer.status().as_u16()));
    }
    let picture = answer.bytes().await;
    picture.map_err(|error| unavailable(error.to_string()))
}

/// The avatar at this address, `None` when it can't be reached.
pub async fn avatar(address: &str) -> Option<Arc<Bytes>> {
    let avatar = AVATARS.get(address, false, fetched(address)).await;
    avatar
        .inspect_err(
            |error| tracing::warn!(%error, "avatar injoignable pour une carte de personnage"),
        )
        .ok()
}

/// The avatar at the size of the portrait, `None` when it can't be read.
fn resized(avatar: &[u8]) -> Option<Pixmap> {
    let side = (RADIUS * 2.0) as u32;
    let picture = base_images::read(avatar)?;
    let picture = picture.resize_exact(side, side, FilterType::Triangle);
    let mut pixels = Pixmap::new(side, side)?;
    let places = pixels.pixels_mut().iter_mut();
    for (place, color) in places.zip(picture.into_rgba8().pixels()) {
        let [red, green, blue, opacity] = color.0;
        *place = ColorU8::from_rgba(red, green, blue, opacity).premultiply();
    }
    Some(pixels)
}

pub fn portrait(canvas: &mut Canvas, avatar: Option<&[u8]>, name: &str) {
    let medal = Outline::circle(X, Y, RADIUS);
    let picture = avatar.and_then(resized);
    if avatar.is_some() && picture.is_none() {
        tracing::warn!("avatar illisible pour une carte de personnage");
    }
    if let Some(picture) = &picture {
        let corner = Transform::from_translate((X - RADIUS) as f32, (Y - RADIUS) as f32);
        let (pad, exact) = (SpreadMode::Pad, FilterQuality::Nearest);
        let shade = Pattern::new(picture.as_ref(), pad, exact, 1.0, corner);
        canvas.fill(&medal, shade);
    } else {
        canvas.fill(&medal, SOFT_VIOLET);
        let first = name.trim().chars().next().unwrap_or('?');
        let first: String = first.to_uppercase().collect();
        canvas.write(&first, (X, Y), RADIUS, TEXT, Side::Center);
    }
    canvas.stroke(&Outline::circle(X, Y, RADIUS + 3.0), &pen(3.0), VIOLET);
}

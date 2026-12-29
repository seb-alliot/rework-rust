//! `/seasonal-skin/{season}`: the ornaments of a season, `SeasonalSkin.svelte`.
//! `seasonal_skin.js` asks for them once it knows the season and what the member kept in
//! their preferences.
use runique::chrono::Datelike;
use runique::{
    axum::extract::{Path, Request},
    prelude::*,
};

use crate::rendered;
use base_auth::signed_in::SignedIn;
use tools::writing::{kept_texts::kept_texts, translated_texts::Texts};

const TEMPLATE: &str = "pages/seasonal_skin.html";

const TEXTS: &[&str] = &[
    "seasonal_notice_disable",
    "seasonal_notice_keep",
    "seasonal_notice_text",
    "seasonal_santa_hohoho",
    "seasonal_sleigh_caught",
];

/// How many ornaments fall at once.
const FALLING: usize = 14;

/// What `pages/seasonal_skin.html` shows.
#[derive(Serialize)]
struct SeasonalSkin {
    is_winter: bool,
    falling: Vec<&'static str>,
    text: &'static Texts,
}

/// Whether it is the winter of `seasonal_skin.js`: December, and until the 6th of January.
pub fn is_winter() -> bool {
    let today = Utc::now();
    matches!((today.month(), today.day()), (12, _) | (1, ..=6))
}

pub async fn seasonal_skin(Path(season): Path<String>, _: SignedIn, request: Request) -> Response {
    let ornaments = match season.as_str() {
        "winter" => ["❄", "❅", "❆"],
        "easter" => ["🥚", "🌷", "🐣"],
        "halloween" => ["🎃", "🦇", "🍂"],
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let skin = SeasonalSkin {
        is_winter: season == "winter",
        falling: ornaments.into_iter().cycle().take(FALLING).collect(),
        text: kept_texts(TEXTS),
    };
    rendered(request, TEMPLATE, "skin", &skin).await
}

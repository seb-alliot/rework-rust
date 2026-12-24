//! `/{guild_id}/giveaways[/{giveaway_id}]`: the giveaways of a server, then one
//! of them, as their messages on Discord tell them.
mod bot_answers;
mod page_content;

use runique::{axum::extract::Request, prelude::*};

use super::{Notice, open_public_page, rendered};
use crate::is_plain;
use base::bot::relay::read_from_bot_or_why;
use bot_answers::Answer;
use page_content::GiveawaysPage;
use pages_core::dashboard::shared::writing::translated_texts::{Texts, text};

const TEMPLATE: &str = "pages/public_server/giveaways.html";

/// Only the list has its like on a site.
const OLD_AS: &str = "giveaways";

const TEXTS: &[&str] = &[
    "giveaway_public_back",
    "giveaway_public_channel",
    "giveaway_public_countdown_over",
    "giveaway_public_creator",
    "giveaway_public_creator_unknown",
    "giveaway_public_description_title",
    "giveaway_public_header_subtitle",
    "giveaway_public_join_hint",
    "giveaway_public_no_winners",
    "giveaway_public_rewards_title",
    "giveaway_public_stat_active",
    "giveaway_public_stat_participants",
    "giveaway_public_stat_total",
    "giveaway_public_stat_winners",
    "giveaway_public_status_ended",
    "giveaway_public_time_left",
    "giveaway_public_validation_required",
    "giveaway_public_view_on_discord",
    "giveaway_public_winners_hidden",
    "giveaway_public_winners_pending_note",
    "giveaway_public_winners_title",
];

#[derive(Deserialize)]
pub struct InPath {
    guild_id: String,
    #[serde(default)]
    giveaway_id: Option<String>,
}

pub async fn giveaways(
    Path(InPath {
        guild_id,
        giveaway_id,
    }): Path<InPath>,
    Extension(engine): Extension<AEngine>,
    request: Request,
) -> Response {
    if giveaway_id.as_deref().is_some_and(|id| !is_plain(id)) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let old_as = giveaway_id.is_none().then_some(OLD_AS);
    let request = match open_public_page(&engine, &guild_id, old_as, request).await {
        Ok(request) => request,
        Err(answer) => return answer,
    };
    let (parts, body) = request.into_parts();
    let list = format!("/{guild_id}/giveaways");
    let address = match &giveaway_id {
        Some(id) => format!("/api/public/guilds{list}/{id}"),
        None => format!("/api/public/guilds{list}"),
    };
    let answer = read_from_bot_or_why::<Answer>(&parts, &address).await;
    let page = GiveawaysPage::of(guild_id, list, giveaway_id.is_some(), answer);
    rendered(
        Request::from_parts(parts, body),
        TEMPLATE,
        "giveaways",
        &page,
    )
    .await
}

fn not_found_notice() -> Notice {
    Notice::new(
        "search",
        text("giveaway_public_not_found_title"),
        text("giveaway_public_not_found_desc"),
    )
}

/// What the page says when it has nothing to show.
fn notice_of(answer: &Answer, is_one: bool) -> Option<Notice> {
    let said = |title: &str, about: &str| Some(Notice::new("gift", text(title), text(about)));
    if !answer.enabled {
        said(
            "giveaway_public_disabled_title",
            "giveaway_public_disabled_desc",
        )
    } else if is_one && answer.giveaway.is_none() {
        Some(not_found_notice())
    } else if !is_one && answer.giveaways.is_empty() {
        said("giveaway_public_empty_title", "giveaway_public_empty_desc")
    } else {
        None
    }
}

/// The units of the clocks, under the names `js/shared/server_page.js` reads.
pub(super) fn clock_texts() -> Texts {
    [
        ("days", "giveaway_public_cd_days"),
        ("hours", "giveaway_public_cd_hours"),
        ("minutes", "giveaway_public_cd_minutes"),
        ("seconds", "giveaway_public_cd_seconds"),
    ]
    .into_iter()
    .map(|(unit, name)| (unit, text(name)))
    .collect()
}

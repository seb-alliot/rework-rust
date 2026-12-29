//! `/{guild_id}/giveaways[/{giveaway_id}]`: the giveaways of a server, then one
//! of them, as their messages on Discord tell them.
mod bot_answers;
mod page_content;

use runique::{
    axum::extract::Request,
    prelude::{serde_json::json, *},
};

use super::{Notice, open_public_page, rendered};
use crate::is_plain;
use base_web::request::VisitorIp;
use bot_answers::Answer;
use guild_giveaways::public_page;
use page_content::GiveawaysPage;
use tools::{
    answers::route_answers::{path_of, read_answer_or_why},
    writing::translated_texts::text,
};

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
    visitor: VisitorIp,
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
    let (server, asked) = (guild_id.clone(), giveaway_id.clone());
    let answer = read_answer_or_why::<Answer>(async move {
        let engine = Extension(engine);
        match asked {
            Some(giveaway_id) => {
                let path = path_of(json!({ "guild_id": server, "giveaway_id": giveaway_id }))?;
                public_page::read_one(engine, visitor, path).await
            }
            None => public_page::read(engine, visitor, Path(server)).await,
        }
    })
    .await;
    let list = format!("/{guild_id}/giveaways");
    let page = GiveawaysPage::of(guild_id, list, giveaway_id.is_some(), answer);
    rendered(request, TEMPLATE, "giveaways", &page).await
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

/// The units of the clocks, under the names `shared/public/server_page.js` reads.
const CLOCK_TEXTS: &[(&str, &str)] = &[
    ("days", "giveaway_public_cd_days"),
    ("hours", "giveaway_public_cd_hours"),
    ("minutes", "giveaway_public_cd_minutes"),
    ("seconds", "giveaway_public_cd_seconds"),
];

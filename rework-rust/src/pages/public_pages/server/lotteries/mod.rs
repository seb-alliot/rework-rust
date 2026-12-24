//! `/{guild_id}/lotteries[/{lottery_id}]`: the open lotteries of a server and
//! the latest drawn, then one of them: its prizes, its offers and its winners,
//! never who took part nor what they bought.
mod bot_answers;
mod page_content;

use runique::{
    axum::extract::Request,
    prelude::{serde_json::json, *},
};

use super::{Notice, open_public_page, rendered};
use crate::is_plain;
use base::common::web::request::VisitorIp;
use bot_answers::Answer;
use guild_lotteries::public_page;
use page_content::LotteriesPage;
use pages_core::dashboard::shared::{
    answers::route_answers::{path_of, read_answer_or_why},
    writing::translated_texts::text,
};

const TEMPLATE: &str = "pages/public_server/lotteries.html";

const WINNERS_ON_A_CARD: usize = 3;

const TEXTS: &[&str] = &[
    "lot_btn_view_discord",
    "lot_draw_due",
    "lot_offers_heading",
    "lot_prizes_heading",
    "lot_public_back",
    "lot_public_draw",
    "lot_public_join_hint",
    "lot_public_no_winner",
    "lot_public_subtitle",
    "lot_stat_participants",
    "lot_stat_tickets",
    "lot_status_drawn",
    "lot_winners_heading",
];

#[derive(Deserialize)]
pub struct InPath {
    guild_id: String,
    #[serde(default)]
    lottery_id: Option<String>,
}

pub async fn lotteries(
    Path(InPath {
        guild_id,
        lottery_id,
    }): Path<InPath>,
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    request: Request,
) -> Response {
    if lottery_id.as_deref().is_some_and(|id| !is_plain(id)) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let request = match open_public_page(&engine, &guild_id, None, request).await {
        Ok(request) => request,
        Err(answer) => return answer,
    };
    let (server, asked) = (guild_id.clone(), lottery_id.clone());
    let answer = read_answer_or_why::<Answer>(async move {
        let engine = Extension(engine);
        match asked {
            Some(lottery_id) => {
                let path = path_of(json!({ "guild_id": server, "lottery_id": lottery_id }))?;
                public_page::read_one(engine, visitor, path).await
            }
            None => public_page::read(engine, visitor, Path(server)).await,
        }
    })
    .await;
    let page = LotteriesPage::of(guild_id, lottery_id.is_some(), answer);
    rendered(request, TEMPLATE, "lotteries", &page).await
}

fn not_found_notice() -> Notice {
    Notice::new(
        "search",
        text("lot_public_not_found_title"),
        text("lot_public_not_found_desc"),
    )
}

/// What the page says when it has nothing to show.
fn notice_of(answer: &Answer, is_one: bool) -> Option<Notice> {
    let said = |title: &str, about: &str| Some(Notice::new("ticket", text(title), text(about)));
    if !answer.enabled {
        said("lot_public_disabled_title", "lot_public_disabled_desc")
    } else if is_one && answer.lottery.is_none() {
        Some(not_found_notice())
    } else if !is_one && answer.lotteries.is_empty() {
        said("lot_public_empty_title", "lot_public_empty_desc")
    } else {
        None
    }
}

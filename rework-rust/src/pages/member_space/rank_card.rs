//! The card of `/rank`, which the member changes from here too.
use std::time::Duration;

use runique::{http::request::Request as Page, prelude::*};

use super::{PATH, member::Member, texts::TEXTS};
use base_web::request::JsonBody;
use dashboard_frame::{economy::page_writes::answer_of_write, visit::member_visit::render_page};
use forms_user::RankCard as SentCard;
use guild_core::user::rank_card;
use page_profile::{rank_card::RankCard, saved::RankCardAnswer};
use tools::{
    forms::htmx_forms::{accepted, refused, with_failure_message},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const TEMPLATE: &str = "pages/member_space/_rank_card.html";
pub(super) const ADDRESS: &str = "/api/user/rank-card";
/// Past it, the card shows as unavailable.
pub(super) const BOT_PATIENCE: Duration = Duration::from_secs(4);

#[derive(Serialize)]
struct Shown {
    rank_card: RankCard,
    text: &'static Texts,
}

/// `POST /me/rank_card/save`
pub async fn save(
    Extension(engine): Extension<AEngine>,
    member: Member,
    request: Page,
) -> Response {
    let written = match accepted::<SentCard>(&request, SentCard::NAME).await {
        Ok(form) => {
            let sent = JsonBody(form.sent());
            let engine = Extension(engine);
            // A large future.
            let written = Box::pin(rank_card::save_rank_card(engine, member.signed_in(), sent));
            answer_of_write(written).await
        }
        Err(failure) => Err(failure),
    };
    if let Err(failure) = written {
        return refused(&request, failure, PATH).await;
    }
    let card = member.read::<RankCardAnswer>(ADDRESS);
    let card = tokio::time::timeout(BOT_PATIENCE, card).await;
    let shown = Shown {
        rank_card: RankCard::of(card.ok().and_then(Result::ok)),
        text: kept_texts(TEXTS),
    };
    let part = render_page(request, TEMPLATE, None, "space", &shown);
    with_failure_message(part, &text("rc_saved"))
}

//! The card of `/rank`, which the member changes from here too.
use runique::{http::request::Request as Page, prelude::*};

use super::{PATH, member::Member, texts::TEXTS};
use base_auth::signed_in::SignedIn;
use base_web::request::JsonBody;
use dashboard_frame::{economy::page_writes::answer_of_write, visit::member_visit::render_page};
use forms_user::RankCard as SentCard;
use guild_core::user::rank_card;
use page_profile::{rank_card::RankCard, saved::RankCardAnswer};
use tools::{
    answers::route_answers::read_answer,
    forms::htmx_forms::{accepted, refused, with_failure_message},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const TEMPLATE: &str = "pages/member_space/_rank_card.html";

#[derive(Serialize)]
struct Shown {
    rank_card: RankCard,
    text: &'static Texts,
}

/// The card as the member left it, `None` when it can't be read.
pub(super) async fn kept(engine: AEngine, member: SignedIn) -> Option<RankCardAnswer> {
    read_answer(rank_card::read(Extension(engine), member)).await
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
            let engine = Extension(engine.clone());
            // A large future.
            let written = Box::pin(rank_card::save_rank_card(engine, member.signed_in(), sent));
            answer_of_write(written).await
        }
        Err(failure) => Err(failure),
    };
    if let Err(failure) = written {
        return refused(&request, failure, PATH).await;
    }
    let shown = Shown {
        rank_card: RankCard::of(kept(engine, member.signed_in()).await),
        text: kept_texts(TEXTS),
    };
    let part = render_page(request, TEMPLATE, None, "space", &shown);
    with_failure_message(part, &text("rc_saved"))
}

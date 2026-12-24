//! A line of the offers or of the prizes of the form: one more, or the same one once
//! another kind is picked.
use runique::{http::request::Request as Page, prelude::*};

use super::{
    PATH, TEXTS,
    answer::Answer,
    form::{Form, Kind, Known, OfferRow, PrizeRow, Start},
    labels::Labels,
};
use base::common::web::response::Failure;
use form_shared::page_form::{free_line, line_start};
use guild_lotteries::{
    formulaires::{MOST_OFFERS, MOST_PRIZES, OFFERS, PRIZES},
    listing,
};
use pages_core::dashboard::shared::{
    answers::route_answers::read_answer,
    page::{
        member_visit::{Visit, render_page},
        page_links::link_to,
    },
    people::assignable_roles::AssignableRoles,
    writing::translated_texts::{Texts, texts},
};

const LINE: &str = "pages/dashboard/economy/_lottery_line.html";

/// What `pages/dashboard/economy/_lottery_line.html` shows: one of the two.
#[derive(Serialize)]
struct Line {
    form: Form,
    kind: Kind,
    offer: Option<OfferRow>,
    prize: Option<PrizeRow>,
    text: Texts,
}

/// `GET /lotteries/{list}/line`: `kind` for a new line, `at` for one whose kind changed.
pub async fn line(
    Query(sent): Query<StrMap>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    if !visit.member.access.can_manage_settings() {
        return Ok(StatusCode::FORBIDDEN.into_response());
    }
    let (list, most) = match request.get_path("list") {
        Some(OFFERS) => (OFFERS, MOST_OFFERS),
        Some(PRIZES) => (PRIZES, MOST_PRIZES),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let known_line = sent.get("at").and_then(|at| at.parse().ok());
    let known_line = known_line.filter(|at: &usize| *at < most);
    let Some(at) = known_line.or_else(|| free_line(&sent, "", list, most)) else {
        // Full: nothing is added.
        return Ok(StatusCode::NO_CONTENT.into_response());
    };
    let start = line_start("", list, at);
    let kind = if known_line.is_some() {
        sent.get(&format!("{start}kind"))
    } else {
        sent.get("kind")
    };
    let kind = kind.map(String::as_str).unwrap_or_default();

    let (answer, roles) = tokio::join!(
        read_answer::<Answer>(listing::read(visit.engine(), visit.member.clone())),
        AssignableRoles::ask(&visit),
    );
    let Some(mut answer) = answer else {
        return Ok(StatusCode::BAD_GATEWAY.into_response());
    };
    let roles = roles.given_by(answer.bot_role_access.take());
    let labels = Labels::of(&answer, &roles);
    let mut form = Form::of(
        Start::Blank,
        Known {
            answer: &answer,
            labels: &labels,
            channels: Vec::new(),
            roles: Vec::new(),
            address: &link_to(visit.guild_id(), PATH),
            guild_id: visit.guild_id(),
            zone: chrono_tz::UTC,
        },
    );
    let field = |name: &str| {
        let written = sent.get(&format!("{start}{name}"));
        written.map(String::as_str).unwrap_or_default()
    };
    form.keep(field("itemId"), field("roleId"), &labels);
    let is_offer = list == OFFERS;
    let Some(kind) = form.kind(is_offer, kind) else {
        return Ok(StatusCode::BAD_REQUEST.into_response());
    };
    let line = Line {
        offer: is_offer.then(|| OfferRow::sent(at, &kind, field)),
        prize: (!is_offer).then(|| PrizeRow::sent(at, &kind, field)),
        kind,
        form,
        text: texts(TEXTS),
    };
    Ok(render_page(request, LINE, None, "line", &line))
}

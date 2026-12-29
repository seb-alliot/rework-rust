//! Those who entered a contest.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use crate::{PATH, show};
use base_web::response::Failure;
use dashboard_frame::{
    community::bot_deeds::done_by,
    visit::{member_visit::OwnVisit, opened_page::OpenedPage},
};
use guild_core::access::Own;
use guild_giveaways::draws;
use tools::{
    answers::route_answers::{path_of, path_with},
    forms::htmx_forms::{check_action, is_from_htmx, refused},
};

/// `POST /giveaways/contests/{contest_id}/entrants/{user_id}/{deed}`: `remove` from this
/// contest, `block` from all of them, or `reinstate`. The list alone says it is done.
pub async fn change_entrant(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let contest_id = request.get_path("contest_id").unwrap_or_default();
    let user_id = request.get_path("user_id").unwrap_or_default();
    let (shared, member) = (visit.engine(), Own(visit.member.clone()));
    let named = || path_with("user_id", user_id);
    let written = match request.get_path("deed") {
        Some("remove") => {
            let entrant = path_of(json!({ "giveaway_id": contest_id, "user_id": user_id }))?;
            done_by(draws::remove_entrant(shared, member, entrant)).await
        }
        Some("block") => done_by(draws::block(shared, member, named()?)).await,
        Some("reinstate") => done_by(draws::let_back_in(shared, member, named()?)).await,
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let opened = OpenedPage::of(&visit, &request, PATH);
    if let Err(failure) = written {
        return Ok(refused(&request, failure, &opened.address()).await);
    }
    if !is_from_htmx(&request.headers) {
        return Ok(opened.again(&request, "").await);
    }
    show(&engine, &visit, request, &opened.tab, &opened.asked()).await
}

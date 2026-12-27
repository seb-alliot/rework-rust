//! The boosts of XP, planned and stopped by the bot.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{tab::part_or_page, told};
use crate::{
    Tab,
    tab_pages::boosts::{Boosts, Draft},
};
use base_web::response::Failure;
use dashboard_frame::visit::{member_visit::Visit, server_clock::clock_of};
use tools::forms::htmx_forms::{check_token, is_from_htmx, refused, sent_field};

const PART: &str = "pages/dashboard/leveling/_xp_boosts.html";
const PATH: &str = "/leveling/boosts";

/// `POST /leveling/gains/boosts`: one more.
pub async fn plan_boost(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let here = Tab::Gains.address(visit.guild_id());
    let draft = Draft::sent(&request);
    let zone = sent_field(&request, "zone");
    let clock = clock_of(&engine, &visit).await?.elsewhere(Some(zone));
    let boost = match draft.asked(&clock) {
        Ok(boost) => boost,
        Err(why) if is_from_htmx(&request.headers) => {
            let boosts = Boosts::alone(&engine, &visit, Some((draft, why))).await?;
            return Ok(part_or_page(&visit, request, PART, boosts, &here));
        }
        Err(why) => {
            let failure = Failure::refused(StatusCode::BAD_REQUEST, &why);
            return Ok(refused(&request, failure, &here).await);
        }
    };
    if let Err(refusal) = visit.send_to_bot(Method::POST, PATH, &boost).await {
        return Ok(refused(&request, told(refusal), &here).await);
    }
    let boosts = Boosts::alone(&engine, &visit, None).await?;
    Ok(part_or_page(&visit, request, PART, boosts, &here))
}

/// `POST /leveling/gains/boosts/{boost_id}/stop`: one under way ends now, one to come
/// is given up.
pub async fn stop_boost(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let here = Tab::Gains.address(visit.guild_id());
    let id = request.get_path("boost_id").unwrap_or_default();
    // It becomes a part of an address.
    let is_plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if id.is_empty() || !id.chars().all(is_plain) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let path = format!("{PATH}/{id}");
    if let Err(refusal) = visit.send_to_bot(Method::DELETE, &path, &json!({})).await {
        return Ok(refused(&request, told(refusal), &here).await);
    }
    let boosts = Boosts::alone(&engine, &visit, None).await?;
    Ok(part_or_page(&visit, request, PART, boosts, &here))
}

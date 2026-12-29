//! The channel and the switches.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value},
        *,
    },
};

use super::{
    tab::{PartOfTab, change, loaded_with_answer, settings_sent},
    tier_roles::{show_roles, told_of},
    told,
};
use crate::{
    Tab, read_overview,
    tab_pages::announcements::{self, Place},
};
use base_web::response::Failure;
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use guild_core::access::Own;
use guild_prestige::{announcement_channel, formulaires::RankingSettings};
use tools::{
    answers::route_answers::read_long_answer_or_why,
    forms::htmx_forms::{check_action, refused},
    page::page_links::link_to,
    writing::{kept_texts::kept_texts, translated_texts::text},
};

const PLACE: &str = "pages/dashboard/leveling/_prestige_announce_place.html";

/// `POST /prestige/annonces/place`: the channel or a switch, as it is picked.
pub async fn save_place(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let sent = settings_sent(&request, &RankingSettings::PLACE).await;
    let is_saved = save_picked(&engine, &visit, sent).await;
    let said = Some(text("prg_saved"));
    show_place(&engine, &visit, request, is_saved, said).await
}

/// `POST /prestige/annonces/channel`: makes the channel and picks it.
pub async fn create_channel(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let created = read_long_answer_or_why::<Value>(async {
        announcement_channel::make(visit.engine(), Own(visit.member.clone())).await
    })
    .await;
    if let Err(refusal) = created {
        let here = Tab::Announcements.address(visit.guild_id());
        return Ok(refused(&request, told(refusal), &here).await);
    }
    let said = text("prg_announce_created");
    show_place(&engine, &visit, request, true, Some(said)).await
}

/// Saves a setting picked in place; `false` when it couldn't be.
async fn save_picked(engine: &AEngine, visit: &Visit, sent: Option<Map<String, Value>>) -> bool {
    let (Some(sent), Some(overview)) = (sent, read_overview(visit).await) else {
        return false;
    };
    match change(engine, visit, &overview, sent).await {
        Ok(_) => true,
        Err(failure) => {
            // Its cause goes in the logs.
            drop(failure.into_response());
            false
        }
    }
}

async fn show_place(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    is_saved: bool,
    said: Option<String>,
) -> Result<Response, Failure> {
    let here = Tab::Announcements.address(visit.guild_id());
    let loaded = match loaded_with_answer(engine, visit, &request, &here).await? {
        Ok(loaded) => loaded,
        Err(answer) => return Ok(answer),
    };
    let channels = server_choices::text_channels(visit).await;
    let place = loaded
        .overview
        .as_ref()
        .map(|overview| announcements::load_place(overview, channels, &request));
    let part: PartOfTab<Option<Place>> = PartOfTab {
        shown: place,
        address: link_to(visit.guild_id(), crate::PATH),
        may_manage: loaded.may_manage,
        text: kept_texts(crate::texts::TEXTS),
    };
    Ok(told_of(request, PLACE, &part, is_saved, said, &here).await)
}

/// `POST /prestige/echelle/switches`: whether the tiers give their role.
pub async fn save_switches(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let sent = settings_sent(&request, &RankingSettings::TIER_ROLES).await;
    let is_saved = save_picked(&engine, &visit, sent).await;
    let said = Some(text("prg_saved"));
    show_roles(&engine, &visit, request, is_saved, said).await
}

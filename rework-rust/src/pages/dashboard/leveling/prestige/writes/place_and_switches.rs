//! The channel and the switches.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};

use super::{
    tab::{PartOfTab, change, loaded_with_answer, settings_sent},
    tier_roles::{show_roles, told_of},
    told,
};
use crate::{
    Tab,
    answer::Overview,
    tab_pages::announcements::{self, Place},
};
use base::common::web::response::Failure;
use guild_prestige::formulaires::RankingSettings;
use pages_core::dashboard::shared::{
    forms::{
        form_choices,
        htmx_forms::{check_action, refused},
    },
    page::{member_visit::Visit, page_links::link_to},
    writing::translated_texts::{text, texts},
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

/// `POST /prestige/annonces/channel`: the bot makes the channel and picks it.
pub async fn create_channel(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let created = visit
        .send_to_bot(Method::POST, "/ranked/announce-channel", &json!({}))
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
    let (Some(sent), Some(overview)) = (sent, visit.ask_bot::<Overview>("/ranked").await) else {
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
    let channels = form_choices::text_channels(visit).await;
    let place = loaded
        .overview
        .as_ref()
        .map(|overview| announcements::load_place(overview, channels, &request));
    let part: PartOfTab<Option<Place>> = PartOfTab {
        shown: place,
        address: link_to(visit.guild_id(), crate::PATH),
        may_manage: loaded.may_manage,
        text: texts(crate::texts::TEXTS),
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

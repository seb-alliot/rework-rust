//! The settings of the tab opened, and their saving.
use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use super::{Answer, Asked, page_content::show, settings, tab_of};
use crate::settings::Places;
use base_web::response::Failure;
use dashboard_frame::{
    security::answers::show_page_again,
    visit::{
        member_visit::{OwnVisit, Visit},
        server_choices,
    },
};
use guild_core::access::Own;
use guild_raid_protection as raid_protection;
use page_settings_cards::{self as settings_cards, Card, read_sent, setting_text};
use tools::{
    answers::route_answers::read_answer,
    forms::{
        form_choices::{Choice, with_missing_ids},
        htmx_forms::{is_from_htmx, refused, saved_form},
    },
    writing::translated_texts::text,
};

/// The settings, and the places their cards offer.
pub(super) struct Saved {
    pub(super) answer: Answer,
    /// The channels of the server.
    pub(super) offered: Vec<Choice>,
    /// The same with those that are saved but gone from Discord, as the two below.
    pub(super) channels: Vec<Choice>,
    pub(super) voice_channels: Vec<Choice>,
    pub(super) roles: Vec<Choice>,
}

impl Saved {
    /// `None` when the bot doesn't answer.
    pub(super) fn read(visit: &Visit) -> impl Future<Output = Option<Self>> {
        Box::pin(async move {
            let (answer, channels, voice_channels, roles) = tokio::join!(
                read_answer::<Answer>(raid_protection::settings::read(
                    visit.engine(),
                    Own(visit.member.clone())
                )),
                server_choices::text_channels(visit),
                server_choices::voice_channels(visit),
                server_choices::roles(visit),
            );
            let answer = answer?;
            let with_saved = |choices: Vec<Choice>, names: &[&str]| {
                let ids: Vec<String> = names
                    .iter()
                    .map(|name| setting_text(&answer.config, name))
                    .filter(|id| !id.is_empty())
                    .collect();
                with_missing_ids(choices, ids.iter().map(String::as_str), "")
            };
            let offered = channels.unwrap_or_default();
            let channels = with_saved(
                offered.clone(),
                &[
                    "antiRaidAlertChannelId",
                    "accountAgeAlertChannelId",
                    "captchaChannelId",
                    "captchaLogChannelId",
                    "scamFilterAlertChannelId",
                    "reportsChannelId",
                    "inviteAlertChannelId",
                    "visionReviewChannelId",
                    "jailChannelId",
                ],
            );
            let voice_channels = with_saved(
                voice_channels.unwrap_or_default(),
                &["captchaVoiceChannelId"],
            );
            let roles = with_saved(
                roles.unwrap_or_default(),
                &[
                    "captchaUnverifiedRoleId",
                    "captchaVerifiedRoleId",
                    "jailRoleId",
                    "reportsTrustedRoleId",
                    "reportsModRoleId",
                ],
            );
            Some(Self {
                answer,
                offered,
                channels,
                voice_channels,
                roles,
            })
        })
    }

    pub(super) fn places(&self) -> Places<'_> {
        Places {
            channels: &self.channels,
            voice_channels: &self.voice_channels,
            roles: &self.roles,
        }
    }

    /// The settings `tab` saves.
    pub(super) fn cards(&self, tab: &str) -> Vec<Card> {
        let config = &self.answer.config;
        let places = self.places();
        let mut cards = match tab {
            "captcha" => settings::captcha(config, &places),
            "scams" => settings::scams(config, &places),
            "vision" => settings::vision(config, &places),
            "jail" => vec![settings::jail(config, &places), settings::cleanup(config)],
            "invites" => settings::invites(config, &places),
            "queues" => Vec::new(),
            _ => settings::detection(config, &places),
        };
        settings_cards::settle_visible_parts(&mut cards, config);
        cards
    }
}

/// `POST` on a tab: its settings.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    raid_protection::settings::check_write(&engine.db, &visit.member).await?;
    let Query(asked) = asked.unwrap_or_default();
    let asked = asked.checked();
    let tab = tab_of(&request);
    let page = asked.address(visit.guild_id(), tab);
    if let Err(why) = save_tab(&engine, &visit, &request, tab).await {
        return Ok(refused(&request, why, &page).await);
    }
    if !is_from_htmx(&request.headers) {
        return Ok(show_page_again(&request, Some("ba_config_saved"), &page).await);
    }
    let parts = show(&engine, &visit, request, tab, asked, None).await?;
    Ok(saved_form(parts))
}

async fn save_tab(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
    tab: &str,
) -> Result<(), Failure> {
    let Some(settings) = Saved::read(visit).await else {
        let why = text("arx_config_unavailable");
        return Err(Failure::refused(StatusCode::BAD_GATEWAY, &why));
    };
    let sent = read_sent(request, &settings.cards(tab), Vec::new()).await?;
    raid_protection::settings::change(engine, &visit.member, sent).await?;
    Ok(())
}

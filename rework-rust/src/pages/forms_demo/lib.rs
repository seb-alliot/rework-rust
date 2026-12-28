//! `/dev/formulaires`: every form of `formulaires/` as its page shows it, once
//! as it opens, once refused, once locked, and as the database refuses it when
//! it can. Nothing is read from the database nor saved: these forms have no
//! address to be sent to. In production, the page doesn't exist.
//!
//! The other forms are drawn whole, folded by theme: `bare_forms`.
mod bare_forms;
mod drawn_forms;
mod page_texts;
mod routes;
mod shown_states;

pub use routes::routes;
use runique::{
    http::request::Request as Page,
    prelude::{IntoResponse, Response, StatusCode, is_dev},
};

use drawn_forms::{show_channel_forms, show_moderation_forms, show_server_forms, show_team_forms};
use forms_administration::{
    AchievementGrant, BrandServer, FeedbackReply, GlobalAdmin, GlobalBan, ServerPlan,
    SubscriptionMove,
};
use forms_channels_management::{RenamedChannel, RenamedOpenChannel};
use forms_linked_channels::MemberSettings;
use forms_network::{AttachedServer, NetworkName};
use forms_nicknames::BannedWord;
use forms_server_settings::{BotLanguage, TimeZone};
use forms_shield_panel::ShieldPanel;
use forms_updates::{Feedback, NewsChannel};
use guild_analytics::formulaires::ChartNote;
use guild_doing_lists::formulaires::{CardComment, NewCard};
use guild_members::formulaires::{LinkedAccount, ModeratorNote};
use guild_recruitment::formulaires::{ApprovedCandidate, Refusal};
use guild_staff::formulaires::ImportedRole;
use guild_tickets::formulaires::{ChannelName, Priority, TicketClosing};
use guild_tutoring::formulaires::LogbookEntry;

const TEMPLATE: &str = "pages/forms_demo.html";

/// The name of each form in `request.form`: `save` looks for its row under it.
const NAMES: &[(&str, &str)] = &[
    ("AchievementGrant", AchievementGrant::NAME),
    ("BrandServer", BrandServer::NAME),
    ("FeedbackReply", FeedbackReply::NAME),
    ("GlobalAdmin", GlobalAdmin::NAME),
    ("GlobalBan", GlobalBan::NAME),
    ("ServerPlan", ServerPlan::NAME),
    ("SubscriptionMove", SubscriptionMove::NAME),
    ("ChartNote", ChartNote::NAME),
    ("RenamedChannel", RenamedChannel::NAME),
    ("RenamedOpenChannel", RenamedOpenChannel::NAME),
    ("CardComment", CardComment::NAME),
    ("NewCard", NewCard::NAME),
    ("MemberSettings", MemberSettings::NAME),
    ("LinkedAccount", LinkedAccount::NAME),
    ("ModeratorNote", ModeratorNote::NAME),
    ("AttachedServer", AttachedServer::NAME),
    ("NetworkName", NetworkName::NAME),
    ("BannedWord", BannedWord::NAME),
    ("ApprovedCandidate", ApprovedCandidate::NAME),
    ("Refusal", Refusal::NAME),
    ("ShieldPanel", ShieldPanel::NAME),
    ("BotLanguage", BotLanguage::NAME),
    ("TimeZone", TimeZone::NAME),
    ("ImportedRole", ImportedRole::NAME),
    ("ChannelName", ChannelName::NAME),
    ("Priority", Priority::NAME),
    ("TicketClosing", TicketClosing::NAME),
    ("LogbookEntry", LogbookEntry::NAME),
    ("Feedback", Feedback::NAME),
    ("NewsChannel", NewsChannel::NAME),
];

pub async fn forms_page(mut page: Page) -> Response {
    if !is_dev() {
        return StatusCode::NOT_FOUND.into_response();
    }

    page.context.insert("names", NAMES);
    page.context.insert("text", &page_texts::of_page());

    show_server_forms(&mut page).await;
    show_moderation_forms(&mut page).await;
    show_channel_forms(&mut page).await;
    show_team_forms(&mut page).await;

    let bare_forms = bare_forms::by_theme(&page);
    page.context.insert("bare_forms", &bare_forms);

    match page.render(TEMPLATE) {
        Ok(response) => response,
        Err(failure) => failure.into_response(),
    }
}

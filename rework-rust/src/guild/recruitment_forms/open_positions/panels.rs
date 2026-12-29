//! The Discord messages that list which positions are open, with a button to apply for
//! each.
// Bot: recruitmentPanelService.ts. The bot writes the same messages, in the same words:
// French, whatever the language of the server.
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::{Expr, extension::postgres::PgExpr};

use base_discord::{
    requests::messages::{
        self, Message,
        components::{Button, Component},
    },
    server_content::channels::to_write_in,
};
use base_settings::SETTINGS;
use base_web::response::Failure;
use base_writing::sent_values::cut_text;
use entities_questionnaires::{custom_form as form, recruitment_panel as panel};
use guild_core::network::data_server;

const OPEN: u32 = 0x57_F2_87;
const CLOSED: u32 = 0xED_42_45;

const HEADING: &str = "STATUT DES RECRUTEMENTS";
const EMPTY: &str = "*Aucun poste dans ce panneau.*";
const APPLY: &str = "Postuler";

/// More buttons don't fit in a message.
const MOST_BUTTONS: usize = 20;
const BUTTONS_IN_ROW: usize = 5;
const LONGEST_LABEL: usize = 80;

async fn drawn(db: &ADb, panel: &panel::Model) -> Result<Message, DbErr> {
    let ids = panel.form_ids.clone().unwrap_or_default();
    let data_id = data_server(db, &panel.guild_id).await;
    let found: Vec<(String, String, bool)> = search!(form::Entity =>
        Id in (ids.clone()), GuildId eq data_id, IsRecruitment eq true)
    .into_select()
    .select_only()
    .columns([form::Column::Id, form::Column::Name, form::Column::IsActive])
    .into_tuple()
    .all(db)
    .await?;
    // In the order chosen on the dashboard; a position removed is gone.
    let positions: Vec<_> = ids
        .iter()
        .filter_map(|id| found.iter().find(|(form_id, ..)| form_id == id))
        .collect();
    let mut open = positions.iter().filter(|(.., is_open)| *is_open).peekable();

    let color = if open.peek().is_some() { OPEN } else { CLOSED };
    let states: Vec<String> = positions
        .iter()
        .map(|(_, name, is_open)| {
            let state = if *is_open { "OPEN ✅" } else { "CLOSED ❌" };
            format!("→ **{name}**\nSTATUT : {state}")
        })
        .collect();
    let states = if states.is_empty() {
        EMPTY.to_string()
    } else {
        states.join("\n\n")
    };
    let mut parts = vec![
        Component::text(format!("### → {}\n**{HEADING}**", panel.title)),
        Component::separator(true),
        Component::text(states),
    ];
    let mut buttons: Vec<Button> = open
        .take(MOST_BUTTONS)
        .map(|(id, name, _)| {
            let label = format!("{APPLY} · {name}");
            let address = format!("{}/form/{id}", SETTINGS.dashboard_url);
            Button::link(address, cut_text(&label, LONGEST_LABEL))
        })
        .collect();
    while !buttons.is_empty() {
        let next = buttons.split_off(buttons.len().min(BUTTONS_IN_ROW));
        parts.push(Component::buttons(buttons));
        buttons = next;
    }
    let container = Component::container(Some(color), parts);
    Ok(Message::components(vec![container]))
}

/// Writes the message of `panel`, or posts it when it is gone.
// Bot: `publishRecruitmentPanel`.
pub async fn publish(db: &ADb, panel: panel::Model) -> Result<panel::Model, Failure> {
    let message = drawn(db, &panel).await?;
    let channel = to_write_in(&panel.guild_id, &panel.channel_id).await?;
    if channel.is_none() {
        let why = runique::translation::t("bot.x11_panelmessage_channel_unavailable");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let known = panel.message_id.as_deref();
    let message_id = messages::edit_or_post(&panel.channel_id, known, &message).await?;
    if known == Some(message_id.as_str()) {
        return Ok(panel);
    }
    let published = panel::ActiveModel {
        id: Set(panel.id),
        message_id: Set(Some(message_id)),
        ..Default::default()
    };
    Ok(published.update(db).await?)
}

/// Writes again the panels that show the form; what fails is only logged.
// Bot: `refreshRecruitmentPanels`.
pub async fn refresh(db: &ADb, form_id: &str) {
    // The servers of a network share their forms: each has its own panels.
    let showing = Expr::col(panel::Column::FormIds).contains(vec![form_id.to_string()]);
    let panels = panel::Entity::find().filter(showing).all(db).await;
    let panels = panels.unwrap_or_else(|error| {
        tracing::error!(%error, form_id, "panneaux de recrutement illisibles");
        Vec::new()
    });
    for panel in panels {
        let panel_id = panel.id.clone();
        if let Err(failure) = publish(db, panel).await {
            let why = failure.said();
            tracing::error!(?why, panel_id, "panneau de recrutement non rafraîchi");
        }
    }
}

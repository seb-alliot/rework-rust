//! An appeal as the staff reads it on Discord, with the menus and the buttons the bot
//! answers.
use runique::{
    prelude::{serde_json::Value, *},
    translation::Lang,
    utils::aliases::ADb,
};

use super::{
    server_rules::ServerRules,
    wording::{Outcome, kind_label, state},
};
use crate::bot_texts::said;
use base_discord::{
    requests::messages::{
        Embed, Message,
        components::{Button, Component, Style},
        edit, is_there,
        menus::{Asked, Choice, Menu},
        post,
    },
    server_content::{channels, emojis::PartialEmoji},
};
use base_settings::SETTINGS;
use base_web::response::Failure;
use base_writing::{format::iso_date, sent_values::cut_text};
use entities_sanctions::{
    ban_appeal::{ActiveModel, BanAppealStatus, Model},
    ban_appeal_sanction::{self as contested, AppealItemOutcome, Model as Contested},
};
use entities_team::staff_server_link as link;
use guild_core::language;

/// Discord takes five rows: the last one is for the buttons.
const MOST_MENUS: usize = 4;
const MOST_ANSWERS: usize = 20;
const LONGEST_NAME: usize = 250;
const LONGEST_VALUE: usize = 1000;
const LONGEST_LIST: usize = 1024;
const LONGEST_CHOSEN: usize = 100;

/// Where the staff handles the appeals.
pub(super) fn staff_page() -> String {
    format!("{}/security/sanctions/appeals", SETTINGS.dashboard_url)
}

/// The sanctions the appeal contests, in the order they were picked.
pub(super) async fn items_of(db: &ADb, appeal_id: &str) -> Result<Vec<Contested>, DbErr> {
    search!(contested::Entity => AppealId eq appeal_id, asc CreatedAt)
        .all(db)
        .await
}

/// Writes the appeal where the staff reads them. The appeal is taken without it: what
/// fails is logged.
pub(super) async fn publish(
    db: &ADb,
    guild_id: &str,
    rules: &ServerRules,
    appeal: &Model,
    items: &[Contested],
) {
    let Some(channel_id) = rules.staff_channel() else {
        return;
    };
    let published = async {
        if !is_of_staff(db, guild_id, channel_id).await? {
            tracing::warn!(guild_id, channel_id, "salon des appels introuvable");
            return Ok(());
        }
        let lang = language::spoken_on(db, guild_id).await;
        let message_id = post(channel_id, &written(appeal, items, lang)).await?;
        ActiveModel {
            id: Set(appeal.id.clone()),
            staff_channel_id: Set(Some(channel_id.to_string())),
            staff_message_id: Set(Some(message_id)),
            ..Default::default()
        }
        .update(db)
        .await?;
        Ok::<_, Failure>(())
    };
    if let Err(error) = published.await {
        let appeal_id = &appeal.id;
        tracing::error!(?error, appeal_id, "appel non annoncé au staff");
    }
}

/// Whether the channel is on the server, or on the one its staff works on.
async fn is_of_staff(db: &ADb, guild_id: &str, channel_id: &str) -> Result<bool, Failure> {
    let Some(channel) = channels::read(channel_id).await? else {
        return Ok(false);
    };
    let Some(place) = channel.guild_id.as_deref() else {
        return Ok(false);
    };
    if !channel.takes_messages() {
        return Ok(false);
    }
    if place == guild_id {
        return Ok(true);
    }
    let linked = search!(link::Entity => MainGuildId eq guild_id, StaffGuildId eq place)
        .count(db)
        .await?;
    Ok(linked > 0)
}

/// Writes the message of the staff again, after a verdict or an answer.
pub(super) async fn refresh(db: &ADb, guild_id: &str, appeal: &Model) {
    let (Some(channel_id), Some(message_id)) = (
        appeal.staff_channel_id.as_deref(),
        appeal.staff_message_id.as_deref(),
    ) else {
        return;
    };
    let refreshed = async {
        if !is_there(channel_id, message_id).await? {
            return Ok(());
        }
        let items = items_of(db, &appeal.id).await?;
        let lang = language::spoken_on(db, guild_id).await;
        edit(channel_id, message_id, &written(appeal, &items, lang)).await?;
        Ok::<_, Failure>(())
    };
    if let Err(error) = refreshed.await {
        let appeal_id = &appeal.id;
        tracing::warn!(?error, appeal_id, "message d'un appel non mis à jour");
    }
}

fn written(appeal: &Model, items: &[Contested], lang: Lang) -> Message {
    let is_decided = !is_open(&appeal.status);
    let menus = items.iter().take(MOST_MENUS).enumerate();
    let mut components: Vec<Component> = menus
        .map(|(place, item)| Component::menu(menu(&appeal.id, place, item, is_decided, lang)))
        .collect();
    components.push(buttons(&appeal.id, is_decided, lang));
    Message::embed(embed(appeal, items, lang)).with_components(components)
}

/// Whether the staff still has to decide.
pub(super) fn is_open(status: &BanAppealStatus) -> bool {
    matches!(
        status,
        BanAppealStatus::Pending | BanAppealStatus::NeedsInfo
    )
}

fn embed(appeal: &Model, items: &[Contested], lang: Lang) -> Embed {
    let text = |key: &str| said(lang, key, &[]);
    let filled = |value: &Option<String>| value.clone().filter(|value| !value.is_empty());
    let (emoji, color, status) = state(&appeal.status, lang);
    let user_id = &appeal.user_id;
    let title = text(if items.is_empty() {
        "y6_appeal_embed_ban"
    } else {
        "y6_appeal_embed_sanction"
    });
    let who = filled(&appeal.user_tag).unwrap_or_else(|| user_id.clone());
    let member = format!("<@{user_id}> (`{user_id}`)");
    let reason = filled(&appeal.ban_reason).unwrap_or_else(|| text("y6_appeal_embed_no_reason"));
    let description = [
        said(lang, "y6_appeal_mod_member", &[("member", &member)]),
        said(lang, "y6_appeal_embed_ban_reason", &[("reason", &reason)]),
        said(lang, "y6_appeal_embed_status", &[("status", &status)]),
    ];

    let mut fields = answers(&appeal.data, lang);
    if !items.is_empty() {
        let lines: Vec<String> = items
            .iter()
            .enumerate()
            .map(|(place, item)| line(place, item, lang))
            .collect();
        let count = items.len().to_string();
        fields.push((
            said(lang, "y6_appeal_embed_contested", &[("count", &count)]),
            cut_text(&lines.join("\n"), LONGEST_LIST).to_string(),
            false,
        ));
    }
    if let Some(asked) = filled(&appeal.info_request) {
        let asked = cut_text(&asked, LONGEST_VALUE).to_string();
        fields.push((text("y6_appeal_embed_info_requested"), asked, false));
    }
    if let Some(answer) = filled(&appeal.info_response) {
        let answer = cut_text(&answer, LONGEST_VALUE).to_string();
        fields.push((text("y6_appeal_embed_info_response"), answer, false));
    }
    if let Some(why) = filled(&appeal.decision_reason) {
        const LONGEST: usize = 900;

        let by = filled(&appeal.decided_by_tag).unwrap_or_else(|| "staff".to_string());
        let why = format!("{}\n- {by}", cut_text(&why, LONGEST));
        fields.push((text("y6_appeal_embed_decision"), why, false));
    }
    Embed {
        title: format!("{emoji} {title} - {who}"),
        color,
        description: Some(description.join("\n")),
        fields,
        footer: Some(said(lang, "y6_appeal_embed_footer", &[("id", &appeal.id)])),
        timestamp: iso_date(&appeal.created_at),
        ..Embed::default()
    }
}

/// What the member wrote in the form, each question by its identifier.
fn answers(data: &Value, lang: Lang) -> Vec<(String, String, bool)> {
    let fields = data.as_object().into_iter().flatten();
    fields
        .filter_map(|(key, value)| {
            let answer = match value {
                Value::Array(several) => several.iter().map(as_text).collect::<Vec<_>>().join(", "),
                value => as_text(value),
            };
            if answer.trim().is_empty() {
                return None;
            }
            let name = key.strip_prefix("appeal_").unwrap_or(key).replace('_', " ");
            let name = match cut_text(&name, LONGEST_NAME) {
                "" => said(lang, "y6_appeal_embed_answer", &[]),
                name => name.to_string(),
            };
            Some((name, cut_text(&answer, LONGEST_VALUE).to_string(), false))
        })
        .take(MOST_ANSWERS)
        .collect()
}

fn as_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        value => value.to_string(),
    }
}

fn line(place: usize, item: &Contested, lang: Lang) -> String {
    const LONGEST_REASON: usize = 180;
    const LONGEST_STATEMENT: usize = 200;

    let outcome = Outcome::of(&item.outcome);
    let kind = kind_label(item.sanction_type.db_value(), lang);
    let at = item.sanction_created_at.and_utc().timestamp();
    let gone = match item.sanction_id {
        Some(_) => String::new(),
        None => format!(" {}", said(lang, "y6_appeal_embed_gone", &[])),
    };
    let statement = match item.member_statement.as_deref() {
        Some("") | None => String::new(),
        Some(statement) => format!("\n   ↳ _{}_", cut_text(statement, LONGEST_STATEMENT)),
    };
    format!(
        "**{}.** {kind} · <t:{at}:d> · {} {}{gone}\n   {}{statement}",
        place + 1,
        outcome.emoji,
        outcome.label(lang),
        cut_text(&item.sanction_reason, LONGEST_REASON),
    )
}

fn menu(appeal_id: &str, place: usize, item: &Contested, is_decided: bool, lang: Lang) -> Menu {
    let choices = [
        (AppealItemOutcome::Upheld, "y6_appeal_select_uphold"),
        (AppealItemOutcome::Archived, "y6_appeal_select_archive"),
        (AppealItemOutcome::Deleted, "y6_appeal_select_delete"),
        (AppealItemOutcome::Locked, "y6_appeal_select_lock"),
    ];
    let choices = choices.into_iter().map(|(outcome, label)| Choice {
        label: said(lang, label, &[]),
        value: outcome.db_value().to_string(),
        description: None,
        emoji: PartialEmoji::written(Outcome::of(&outcome).emoji),
        is_chosen: outcome == item.outcome,
    });
    let kind = kind_label(item.sanction_type.db_value(), lang);
    let current = Outcome::of(&item.outcome).label(lang);
    let shown = format!("{}. {kind} - {current}", place + 1);
    let asked = Asked {
        disabled: is_decided || item.sanction_id.is_none(),
        ..Asked::one(
            format!("appeal_item:{appeal_id}:{}", item.id),
            cut_text(&shown, LONGEST_CHOSEN),
        )
    };
    Menu::of_choices(asked, choices.collect())
}

fn buttons(appeal_id: &str, is_decided: bool, lang: Lang) -> Component {
    let decisions = [
        ("accept", "y6_appeal_button_accept", "✅", Style::Success),
        ("deny", "y6_appeal_button_deny", "❌", Style::Danger),
        ("permdeny", "y6_appeal_button_permdeny", "⛔", Style::Danger),
        ("info", "y6_appeal_button_info", "💬", Style::Secondary),
    ];
    let mut buttons: Vec<Button> = decisions
        .into_iter()
        .map(|(step, label, emoji, style)| {
            Button::new(
                style,
                format!("appeal:{step}:{appeal_id}"),
                said(lang, label, &[]),
            )
            .with_emoji(emoji)
            .disabled(is_decided)
        })
        .collect();
    buttons.push(Button::link(staff_page(), "Dashboard"));
    Component::buttons(buttons)
}

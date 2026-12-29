//! The panel of the tickets and its subjects. Subjects are only added, and the panel is
//! only written where there were none: its words then belong to the staff.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::TransactionTrait,
    utils::aliases::ADb,
};

use crate::{
    bots::profiles::TicketProfile,
    findings::{TicketPanel, TicketSubject},
};
use base_database::db::set_if_present;
use base_web::response::Failure;
use entities_servers::guild;
use guild_core::{hold_server, language::spoken_on, save};

/// The panel read in a message.
pub async fn add_read(db: &ADb, guild_id: &str, panel: &TicketPanel) -> Result<bool, Failure> {
    let words = guild::ActiveModel {
        ticket_embed_title: Set(panel.title.clone()),
        ticket_embed_desc: Set(panel.description.clone()),
        ticket_embed_button_text: Set(panel.button_text.clone()),
        ticket_embed_type: Set(panel.embed_type.to_string()),
        ticket_embed_color: set_if_present(panel.color.clone()),
        ..Default::default()
    };
    add(db, guild_id, &panel.types, words).await
}

/// The usual panel, in the language of the server.
pub async fn add_profile(
    db: &ADb,
    guild_id: &str,
    profile: &TicketProfile,
) -> Result<bool, Failure> {
    let lang = spoken_on(db, guild_id).await;
    let text = |key: &str| lang.get(key).to_string();
    let subjects = profile.subjects.iter().map(|subject| TicketSubject {
        id: subject.id.to_string(),
        label: text(subject.label),
        description: text(subject.description),
        emoji: subject.emoji.to_string(),
    });
    let subjects: Vec<TicketSubject> = subjects.collect();
    let words = guild::ActiveModel {
        ticket_embed_title: Set(text(profile.title)),
        ticket_embed_desc: Set(text(profile.description)),
        ticket_embed_button_text: Set(text(profile.button)),
        ticket_embed_type: Set("DROPDOWN".to_string()),
        ..Default::default()
    };
    add(db, guild_id, &subjects, words).await
}

async fn add(
    db: &ADb,
    guild_id: &str,
    subjects: &[TicketSubject],
    words: guild::ActiveModel,
) -> Result<bool, Failure> {
    let transaction = db.begin().await?;
    hold_server(&transaction, guild_id).await?;
    let kept = guild::Entity::find_by_id(guild_id)
        .select_only()
        .column(guild::Column::TicketTypes)
        .into_tuple::<Option<Value>>()
        .one(&transaction)
        .await?
        .flatten();
    let mut all = match kept {
        Some(Value::Array(kept)) => kept,
        _ => Vec::new(),
    };
    let is_new = all.is_empty();
    let known = all.len();
    for subject in subjects {
        if !all.iter().any(|kept| kept["id"] == subject.id.as_str()) {
            all.push(json!({
                "id": subject.id,
                "label": subject.label,
                "description": subject.description,
                "emoji": subject.emoji,
                "categoryId": null,
                "staffRoleId": null,
                "fields": null,
            }));
        }
    }
    let has_more = all.len() > known;
    if !is_new && !has_more {
        return Ok(false);
    }
    let mut changes = if is_new {
        words
    } else {
        <guild::ActiveModel as Default>::default()
    };
    if has_more {
        changes.ticket_types = Set(Some(Value::Array(all)));
    }
    let is_saved = save(&transaction, guild_id, changes).await?;
    transaction.commit().await?;
    Ok(is_saved)
}

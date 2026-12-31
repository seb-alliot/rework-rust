//! What the moderators keep in writing about a member: `/note`, its menu, and the button of
//! the case.
// Bot: note.ts; interactionHandler.ts, `modal:moderator-note:`.
use runique::prelude::*;

use crate::case::panel::Asked;
use base_database::data_server::data_server;
use base_discord::requests::messages::Message;
use base_writing::sent_values::{cut_text, length};
use discord_shared::{
    checks::failures::Failed,
    screens::forms::{Form, TextField},
    sending::calls::{Call, ChosenMember, CommandCall, FormCall},
};
use entities_servers::member_profile::{Column, Entity};
use guild_members::member_file::moderator_note;
use guild_moderation::bot_texts::said;

/// Then the member.
pub const SENT: &str = "modal:moderator-note:";
const NOTE: &str = "note_content";
const LONGEST: u16 = 1000;
/// Discord takes no more in a field.
const LONGEST_FIELD: u16 = 4000;
const LONGEST_NAME: usize = 35;

pub async fn note(call: &CommandCall) -> Result<(), Failed> {
    open_about(call, call.member("membre")).await
}

pub async fn from_menu(call: &CommandCall) -> Result<(), Failed> {
    open_about(call, call.target_member()).await
}

async fn open_about(call: &CommandCall, target: Option<ChosenMember<'_>>) -> Result<(), Failed> {
    let (Some(guild_id), Some(target)) = (call.guild_id.as_deref(), target) else {
        return Ok(());
    };
    let user = target.user;
    open(call, guild_id, &user.id.to_string(), &user.name).await
}

pub async fn open(call: &Call, guild_id: &str, user_id: &str, name: &str) -> Result<(), Failed> {
    let opened = async {
        let note = written(&call.engine.db, guild_id, user_id).await?;
        call.open_form(&drawn(call, user_id, name, note)).await
    };
    let Err(failure) = opened.await else {
        return Ok(());
    };
    tracing::error!(%failure, guild_id, user_id, "fenêtre de note non affichée");
    let refusal = said(call.lang, "x1_note_error", &[]);
    call.answer_privately(&Message::text(refusal)).await
}

async fn written(db: &ADb, guild_id: &str, user_id: &str) -> Result<String, DbErr> {
    let data_id = data_server(db, guild_id).await;
    let note = search!(Entity => GuildId eq data_id.as_str(), UserId eq user_id)
        .into_select()
        .select_only()
        .column(Column::ModeratorNote)
        .into_tuple::<Option<String>>()
        .one(db)
        .await?;
    Ok(note.flatten().unwrap_or_default())
}

fn drawn(call: &Call, user_id: &str, name: &str, note: String) -> Form {
    let lang = call.lang;
    let name = if length(name) > LONGEST_NAME {
        format!("{}…", cut_text(name, LONGEST_NAME - 1))
    } else {
        name.to_string()
    };
    let title = said(lang, "x1_note_modal_title", &[("name", &name)]);
    // One written on the dashboard may be longer: Discord would refuse the form.
    let own = u16::try_from(length(&note)).unwrap_or(LONGEST_FIELD);
    let mut field = TextField::paragraph(NOTE)
        .optional()
        .hint(said(lang, "x1_note_placeholder", &[]))
        .at_most(own.clamp(LONGEST, LONGEST_FIELD));
    if !note.is_empty() {
        field = field.holding(cut_text(&note, usize::from(LONGEST_FIELD)));
    }
    Form::new(format!("{SENT}{user_id}"), title).with(said(lang, "x1_note_label", &[]), field)
}

pub async fn receive(call: &FormCall) -> Result<(), Failed> {
    let user_id = call.custom_id.strip_prefix(SENT).unwrap_or_default();
    let Some(guild_id) = call.guild_id.as_deref().filter(|_| !user_id.is_empty()) else {
        return Ok(());
    };
    let is_from_case = call.message.is_some();
    if is_from_case {
        call.update_later().await?;
    } else {
        call.answer_later_privately().await?;
    }
    let note = call.text(NOTE).unwrap_or_default().trim().to_string();
    moderator_note::keep(&call.engine.db, guild_id, user_id, Some(note)).await?;
    if is_from_case {
        let panel = Asked::summary(guild_id, user_id).drawn(call).await?;
        return call.edit_answer(&panel).await;
    }
    let done = said(call.lang, "x2_ih_note_updated", &[("userId", user_id)]);
    call.edit_answer(&Message::text(done)).await
}

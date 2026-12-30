//! `POST /staff/{staff_user_id}/notes`: what a manager writes about a member of the
//! staff. A report, unlike a mere note, is copied to the staff's own server.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::Lang,
};

use super::manager_notes::{ManagerNote, NotesInPath};
use crate::{account_in, enter, record_write, refused};
use base_discord::requests::messages::Embed;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{cut_text, text};
use entities_team::{staff_manager_note as note, staff_member, staff_warning as warning};
use guild_core::{
    access::InGuild,
    language,
    network::{data_server, data_server_of},
    staff_server::{self, Alert},
};
use guild_staff_file::stopped;
use member_notifications::{
    kinds::{MANAGER_NOTE, Severity},
    sending::{Notice, Ways, send_or_log},
};

const LONGEST_NOTE: usize = 4000;
const LONGEST_TITLE: usize = 120;
const NOTE: &str = "NOTE";
const CATEGORIES: [&str; 4] = [NOTE, "PRAISE", "WARNING", "FOLLOWUP"];
const YELLOW: u32 = 0xFE_E75C;

/// `{ content, title?, category?, warningId? }`. For administrators.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(NotesInPath { staff_user_id }): Path<NotesInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    account_in(&staff_user_id)?;
    let db = &engine.db;
    enter(db, &member).await?;
    let sent_text = |name: &str| sent.get(name).and_then(Value::as_str);
    let content = cut_text(sent_text("content").unwrap_or_default(), LONGEST_NOTE);
    if content.is_empty() {
        return Err(refused(StatusCode::BAD_REQUEST, "api.staff_note_empty"));
    }
    let staff_data_id = data_server_of(db, &member.guild_id, staff_member::Entity).await;
    let author_id = member.session.user_id.as_str();
    let mut people: HashMap<String, staff_member::Model> = search!(staff_member::Entity =>
        GuildId eq staff_data_id.as_str(), UserId in ([staff_user_id.as_str(), author_id]))
    .all(db)
    .await?
    .into_iter()
    .map(|person| (person.user_id.clone(), person))
    .collect();
    // A manager may write about themselves.
    let author = people.get(author_id).cloned();
    let target = people.remove(&staff_user_id);
    let (Some(target), Some(author)) = (target, author) else {
        return Err(stopped("api.staff_member_not_found"));
    };
    let category = sent_text("category").unwrap_or(NOTE);
    if !CATEGORIES.contains(&category) {
        return Err(stopped("api.staff_note_category_invalid"));
    }
    let warning_id = sent_text("warningId");
    if let Some(warning_id) = warning_id.filter(|id| !id.is_empty()) {
        let known = search!(warning::Entity =>
            Id eq warning_id, GuildId eq staff_data_id.as_str(), StaffUserId eq target.id.as_str())
        .count(db)
        .await?;
        if known == 0 {
            return Err(stopped("api.staff_note_warning_not_found"));
        }
    }
    let title = cut_text(text(sent.get("title")), LONGEST_TITLE);
    let written = note::ActiveModel {
        guild_id: Set(data_server(db, &member.guild_id).await),
        staff_user_id: Set(target.id.clone()),
        author_user_id: Set(author.id.clone()),
        content: Set(content.to_string()),
        category: Set(category.to_string()),
        title: Set((!title.is_empty()).then(|| title.to_string())),
        warning_id: Set(warning_id.map(str::to_string)),
        ..Default::default()
    }
    .insert(db)
    .await?;

    let lang = language::spoken_on(db, &member.guild_id).await;
    if category != NOTE || written.title.is_some() {
        let report = report_of(&lang, &written, &target, &author);
        staff_server::tell(db, &member.guild_id, Alert::InternalReport, report).await;
    }
    tell_target(&engine, &member, &lang, &target, &author).await;
    let details = format!("Note ajoutée pour le membre {staff_user_id}");
    record_write(&engine, &member, "Ajout note manager", &details).await;
    let answer = json!({ "note": ManagerNote::from(&written) });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

/// The name shown on the server, or that of the account.
fn name_of(person: &staff_member::Model) -> Option<&str> {
    let names = [&person.display_name, &person.username];
    let mut names = names.into_iter().filter_map(Option::as_deref);
    names.find(|name| !name.is_empty())
}

fn report_of(
    lang: &Lang,
    written: &note::Model,
    target: &staff_member::Model,
    author: &staff_member::Model,
) -> Embed {
    let someone = lang.get("bot.y6_staff_a_manager");
    let content = match &written.title {
        Some(title) => format!("**{title}**\n{}", written.content),
        None => written.content.clone(),
    };
    let title = lang.get("bot.x9_ss_report_title");
    let category = lang.get("bot.x9_ss_report_category").into_owned();
    let signed = lang.get("bot.x9_ss_report_author").into_owned();
    let author = name_of(author).unwrap_or(&someone).to_string();
    Embed {
        title: title.replace("{target}", name_of(target).unwrap_or(&target.id)),
        description: Some(cut_text(&content, LONGEST_NOTE).to_string()),
        color: YELLOW,
        fields: vec![
            (category, written.category.clone(), true),
            (signed, author, true),
        ],
        ..Embed::default()
    }
}

async fn tell_target(
    engine: &AEngine,
    member: &InGuild,
    lang: &Lang,
    target: &staff_member::Model,
    author: &staff_member::Model,
) {
    let someone = lang.get("bot.y6_staff_a_manager_lower");
    let name = author.display_name.as_deref();
    let name = name.filter(|name| !name.is_empty()).unwrap_or(&someone);
    let title = lang.get("bot.y6_staff_note_title");
    let message = lang.get("bot.y6_staff_note_message");
    let message = message.replace("{author}", name);
    let link = format!("/profile/{}", target.user_id);
    let notice = Notice {
        guild_id: &member.guild_id,
        user_id: &target.user_id,
        kind: &MANAGER_NOTE,
        title: &title,
        message: &message,
        severity: Severity::Info,
        link: Some(&link),
        actor_id: Some(&author.user_id),
        data: None,
    };
    send_or_log(&engine.db, notice, Ways::default()).await;
}
